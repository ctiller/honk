use crate::ast::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_node(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        if self.reachable
            && let Some(message) = self
                .ast
                .surface
                .runtime_eligibility
                .get(&crate::clone::origin_of(self.ast, n))
                .cloned()
        {
            self.error(n, message);
        }
        let v = self.check_node_kind(n, expected);
        if self.catch.frames > 0 {
            self.note_node_fail(n, &v);
        }
        if self.reachable
            && let Some(reads) = self.ast.surface.ghost_reads.get(&n)
        {
            let reads = reads.clone();
            self.check_ghost_reads(&reads);
        }
        v
    }

    fn check_node_kind(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        match self.ast.nodes[n].kind {
            NodeKind::IntLit { .. } => self.check_int_lit(n),
            NodeKind::FltLit { .. } => self.check_flt_lit(n),
            NodeKind::BoolLit(_) => self.check_bool_lit(n),
            NodeKind::NullLit => self.check_null_lit(n, expected),
            NodeKind::SelfRef => self.check_self_ref(n),
            NodeKind::StrLit { .. } => self.check_str_lit(n, expected),
            NodeKind::Ident { .. } => self.check_ident(n),
            NodeKind::ArrayLit { .. } => self.check_array_lit(n, expected),
            NodeKind::StructLit { .. } => self.check_struct_lit(n, expected),
            NodeKind::Unary { .. } => self.check_unary(n),
            NodeKind::Binary { .. } => self.check_binary(n),
            NodeKind::Dot { .. } => self.check_dot(n),
            NodeKind::Index { .. } => self.check_index(n),
            NodeKind::SliceExpr { .. } => self.check_slice_expr(n),
            NodeKind::AsCast { .. } => self.check_as_cast(n),
            NodeKind::ConstFor { .. } => self.check_const_for(n),
            NodeKind::Call { .. } => self.check_call(n, expected),
            NodeKind::Block { .. } => self.check_block(n, expected),
            NodeKind::IfExpr { .. } => self.check_if_expr(n, expected),
            NodeKind::MatchExpr { .. } => self.check_match_expr(n, expected),
            NodeKind::EarlyBlock(_) => self.check_early_block_node(n, expected),
            NodeKind::While { .. } => self.check_while_node(n),
            NodeKind::LoopExpr { .. } => self.check_loop_expr(n, expected),
            NodeKind::ForLoop { .. } => self.check_for_loop_node(n),
            NodeKind::Return { .. } => self.check_return_node(n),
            NodeKind::Break(_) => self.check_break_node(n),
            NodeKind::Continue => self.check_continue_node(n),
            NodeKind::StructDecl(_)
            | NodeKind::EnumDecl(_)
            | NodeKind::AliasDecl(_)
            | NodeKind::HandlerDecl(_) => self.check_decl_node(n),
            // The parser puts none of these where a value is checked: ranges
            // live in for headers, slices and match arms; a function value is
            // a trailing block; statements are checked as statements; `with`
            // is lowered before typechecking; proof statements are erased;
            // InlineBlock is made by the optimizer.
            NodeKind::RangeExpr { .. }
            | NodeKind::FunVal { .. }
            | NodeKind::Defer(_)
            | NodeKind::VarDecl { .. }
            | NodeKind::Assign { .. }
            | NodeKind::IncDec { .. }
            | NodeKind::FnDecl(_)
            | NodeKind::EffectDecl(_)
            | NodeKind::InlineBlock { .. }
            | NodeKind::WithExpr { .. }
            | NodeKind::ProofBy { .. }
            | NodeKind::AssertStmt { .. }
            | NodeKind::ContractStmt(_)
            | NodeKind::CalcStmt(_)
            | NodeKind::RevealStmt { .. } => unreachable!("statement node in value position"),
        }
    }

    pub fn check_int_lit(&mut self, n: NodeId) -> Val {
        let (val, is_uns) = match self.ast.nodes[n].kind {
            NodeKind::IntLit { val, is_uns, .. } => (val, is_uns),
            _ => unreachable!(),
        };
        let mut v = Val::default();
        let s = if is_uns {
            IntStorage::U64
        } else {
            IntStorage::I64
        };
        v.ty = Some(self.ast.int_types[s as usize]);
        if let Some(ft) = self.ast.nodes[n].fixed_type {
            v.ty = Some(ft);
            v.nonneg = is_uns || val >= 0;
            return v;
        }
        v.ck = ConstKind::Int;
        v.ival = val;
        v.uns = is_uns;
        v.nonneg = is_uns || val >= 0;
        v
    }

    pub fn check_flt_lit(&mut self, n: NodeId) -> Val {
        let (val, val32) = match &self.ast.nodes[n].kind {
            NodeKind::FltLit { val, attr } => (*val, flt_at_f32(*val, attr)),
            _ => unreachable!(),
        };
        if let Some(ft) = self.ast.nodes[n].fixed_type {
            return Val {
                ty: Some(ft),
                ..Default::default()
            };
        }
        Val {
            ty: Some(self.ast.flt_types[1]),
            ck: ConstKind::Flt,
            fval: val,
            fval32: Some(val32),
            ..Default::default()
        }
    }

    pub fn check_bool_lit(&mut self, _n: NodeId) -> Val {
        Val {
            ty: Some(self.ast.bool_type),
            ..Default::default()
        }
    }

    pub fn check_null_lit(&mut self, _n: NodeId, expected: Option<TypeId>) -> Val {
        let mut v = Val {
            isnull: true,
            ..Default::default()
        };
        v.prov.writable = true;
        let is_opt = expected.is_some_and(|e| {
            matches!(self.ast.types[e].kind, TypeKind::Ref { optional: true, .. })
        });
        v.ty = Some(if is_opt {
            expected.unwrap()
        } else {
            self.nulltype
        });
        v
    }

    pub fn check_self_ref(&mut self, n: NodeId) -> Val {
        self.error(n, "self is only valid as the initializer of a non-optional relative-reference field of the literal containing it (§3.9)");
    }

    pub fn check_str_lit(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let len = match &self.ast.nodes[n].kind {
            NodeKind::StrLit { val, .. } => val.len() as i64,
            _ => unreachable!(),
        };
        let mut v = Val {
            strlit: true,
            ..Default::default()
        };
        v.set(None, true, None, false);
        v.prov.writable = false;
        if let Some(exp) = expected {
            let tk = self.ast.types[exp].kind.clone();
            match tk {
                TypeKind::Array {
                    akind,
                    sub,
                    size_expr,
                    ..
                } if is_u8(&self.ast.types[sub]) => {
                    self.check_array_count(n, Some(exp), len);
                    let sz = self.array_size(exp);
                    if akind == ArrayKind::Fixed && sz != len {
                        self.error(
                            n,
                            format!(
                                "string literal of length {} does not fit {}",
                                len,
                                self.type_str(exp)
                            ),
                        );
                    }
                    if akind == ArrayKind::Limited && size_expr.is_some() && sz < len {
                        self.error(
                            n,
                            format!(
                                "string literal of length {} exceeds the capacity of {}",
                                len,
                                self.type_str(exp)
                            ),
                        );
                    }
                    v.ty = Some(exp);
                    return v;
                }
                TypeKind::Slice { sub } if is_u8(&self.ast.types[sub]) => {
                    v.ty = Some(self.cu8slice);
                    return v;
                }
                _ => {}
            }
        }
        v.ty = Some(self.cu8slice);
        v
    }

    pub fn check_ident(&mut self, n: NodeId) -> Val {
        let (name, ns) = match &self.ast.nodes[n].kind {
            NodeKind::Ident { name, ns } => (name.clone(), ns.clone()),
            _ => unreachable!(),
        };
        if !self.ast.nodes[n].expansion_error.is_empty() {
            let err = self.ast.nodes[n].expansion_error.clone();
            self.error(n, err);
        }
        self.local_qualifier(&name, n);
        if let Some(vd) = self.lookup_var(&name, &ns, Some(n)) {
            if self.block_type_hides_var(&name, vd) {
                self.error(n, format!("{name} is a type, not a value"));
            }
            self.ast.nodes[n].vdef = Some(vd);
            if self.deferbodies != 0 {
                self.note_defer_mention(vd);
            }
            if !self.flex_locals.is_empty() {
                self.note_flex_use(vd, Some(n));
            }
            self.require_assigned(vd, n);
            let mut v = Val::default();
            let t = self.ast.vardefs[vd]
                .narrowed
                .or(self.ast.vardefs[vd].ty)
                .unwrap();
            v.ty = Some(self.load_type(t));
            let cq = self.ast.vardefs[vd]
                .ty
                .is_some_and(|vt| self.ast.types[vt].cq);
            let constant = self.ast.vardefs[vd].is_global && !self.ast.vardefs[vd].is_var;
            if matches!(
                self.ast.types[t].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            ) {
                v.prov = self.ref_prov_of(vd);
                v.prov.const_path |= cq || constant;
                v.prov.writable &= !cq && !constant;
                v.lvalue = matches!(self.ast.types[t].kind, TypeKind::Slice { .. });
                if v.lvalue {
                    v.slot.set(Some(vd), true, None, false);
                    // The variable's own slot, no more writable than its
                    // binding (§9.5); but a slice declared `const` keeps its
                    // elements read-only by its type (§2.4), and its slot
                    // is writable (§4.4).
                    v.slot.writable =
                        (v.prov.writable || cq) && !self.ast.vardefs[vd].copy_bind && !constant;
                    v.hasslot = true;
                }
            } else if self.ast.vardefs[vd].r#unsized {
                v.r#unsized = true;
                v.unsized_param = self.ast.vardefs[vd].unsized_origin.or(Some(vd));
            } else {
                v.set(Some(vd), true, None, false);
                v.prov.byte_view = self.ast.vardefs[vd].content_byte_view;
                v.prov.const_path = cq || constant;
                // A constant global grants read only (language §9.6, §11.1).
                v.prov.writable = !self.ast.vardefs[vd].copy_bind && !cq && !constant;
                v.prov.reusable = self.ast.vardefs[vd].reusable;
                v.nonneg = self.ast.vardefs[vd].nonneg;
                if self.ast.vardefs[vd].nonneg {
                    v.nonnegfrom = Some(vd);
                }
                let is_flt = self.ast.vardefs[vd].ty.is_some_and(|vt| {
                    matches!(self.ast.types[vt].kind, TypeKind::PrimFloat { .. })
                });
                // A writable alias prevents treating a local's initial
                // integer value as its value at subsequent reads.
                let int_constant = self.ast.vardefs[vd].const_lit
                    && (self.ast.vardefs[vd].is_global || self.ast.vardefs[vd].ref_write.is_none());
                if self.ast.vardefs[vd].const_lit && is_flt {
                    v.litfloat = true;
                    if self.ast.vardefs[vd].const_flt {
                        v.ck = ConstKind::Flt;
                        v.fval = self.ast.vardefs[vd].const_fval;
                    }
                    v.constfrom = Some(vd);
                } else if int_constant && self.ast.vardefs[vd].const_not {
                    v.flexint = true;
                    v.notconst = true;
                    let cval = self.ast.vardefs[vd].const_val;
                    v.litlo = !cval;
                    v.lithi = !cval;
                    v.constfrom = Some(vd);
                } else if int_constant {
                    v.ck = ConstKind::Int;
                    v.ival = self.ast.vardefs[vd].const_val;
                    v.uns = self.ast.vardefs[vd].const_uns;
                    v.constfrom = Some(vd);
                }
                v.lvalue = true;
                if self.holds_plain_ref(v.ty.unwrap()) {
                    v.holderset = true;
                    v.holderfrom = Some(vd);
                    if self.ast.vardefs[vd].is_global {
                        v.contents.set(None, false, None, false);
                    } else {
                        v.contents = self.ast.vardefs[vd].contents.clone();
                    }
                }
            }
            return v;
        }
        let mut fb = None;
        if let Some(t) = self.lookup_type_param(&name, &mut fb) {
            self.error(
                n,
                format!(
                    "type parameter {} is bound to the type {}, not a value",
                    name,
                    self.type_str(t)
                ),
            );
        }
        if let Some(fb_val) = fb {
            return Val {
                ty: Some(self.fntype),
                fnv: Some(fb_val),
                ..Default::default()
            };
        }
        let mut env = None;
        let fns = self.lookup_local_fns(&name, &mut env);
        if !fns.is_empty() {
            self.ast.nodes[n].fnref = Some(fns[0]);
            return Val {
                ty: Some(self.fntype),
                fnv: Some(self.local_fn_value(&fns, env)),
                ..Default::default()
            };
        }
        let std = self.std_here();
        let cands = self.ast.lookup_functions_in(&name, &ns, std).to_vec();
        if !cands.is_empty() {
            self.ast.nodes[n].fnref = Some(cands[0]);
            for &sf in &cands {
                if self.ast.functions[sf].broken_sig {
                    self.abandon();
                }
            }
            let fnv = FnValBind {
                named: Some(cands[0]),
                set: if cands.len() > 1 { cands } else { Vec::new() },
                ..Default::default()
            };
            return Val {
                ty: Some(self.fntype),
                fnv: Some(fnv),
                ..Default::default()
            };
        }
        if let Some((k, _)) = self.ast.lookup_kind(&name, &ns, std) {
            self.error(n, format!("{name} is a {}, not a value", k.what()));
        }
        self.error(n, format!("unknown identifier: {}", name));
    }

    pub fn natural_array_type(
        &mut self,
        elem: TypeId,
        count: i64,
        line: Line,
        n: NodeId,
    ) -> TypeId {
        if elem == self.fntype {
            self.error(n, "function values cannot be stored in arrays (§7.6)");
        }
        self.no_zero_size_element(elem, line);
        if self.class_of(elem) == SizeClass::Fixed {
            return self.ast.array_of(elem, ArrayKind::Fixed, line, count);
        }
        let t = self.ast.array_of(elem, ArrayKind::Var, line, 0);
        self.validate_type(t, line, ValidPos::Local);
        t
    }

    pub fn check_array_lit(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let mut v = Val {
            fresharray: true,
            ..Default::default()
        };
        let mut deep = LitDeep::default();
        let (elems, fill_val, fill_count, cap_expr) = match &self.ast.nodes[n].kind {
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => (elems.clone(), *fill_val, *fill_count, *cap_expr),
            _ => unreachable!(),
        };
        if let Some(cap) = cap_expr {
            self.check_int_any(cap);
            let valid = expected.is_some_and(|exp| match &self.ast.types[exp].kind {
                TypeKind::Array {
                    akind, size_expr, ..
                } => *akind == ArrayKind::Limited && size_expr.is_none(),
                _ => false,
            });
            if !valid {
                self.error(n, "[..cap] constructs a limited array of construction-time capacity; it needs a T[..] destination");
            }
            v.ty = expected;
            return v;
        }
        let mut litelems = true;
        let (mut litlo, mut lithi) = (i64::MAX, i64::MIN);
        let line = self.ast.nodes[n].line;
        let mut elem: Option<TypeId> = None;
        let (mut wantcount, mut capacity) = (-1i64, -1i64);

        if let Some(exp) = expected {
            match self.ast.types[exp].kind {
                TypeKind::Array {
                    akind,
                    sub,
                    size_expr,
                    ..
                } => {
                    elem = Some(sub);
                    if akind == ArrayKind::Fixed {
                        wantcount = self.array_size(exp);
                    }
                    if akind == ArrayKind::Limited && size_expr.is_some() {
                        capacity = self.array_size(exp);
                    }
                }
                TypeKind::Slice { sub } => elem = Some(sub),
                _ => {}
            }
        }

        if let Some(mut fv) = fill_val {
            let fc = fill_count.unwrap();
            let cnt = self.fill_count(fc);
            if cnt < 0 {
                self.error(n, "array fill count cannot be negative");
            }
            self.check_array_count(n, expected, cnt);
            let fc_line = self.ast.nodes[fc].line;
            let new_fc = self.ast.new_node(
                NodeKind::IntLit {
                    val: cnt,
                    attr: String::new(),
                    is_uns: false,
                },
                fc_line,
            );
            self.ast.nodes[new_fc].expr_type = Some(self.ast.int_types[IntStorage::I64 as usize]);
            if let NodeKind::ArrayLit {
                ref mut fill_count, ..
            } = self.ast.nodes[n].kind
            {
                *fill_count = Some(new_fc);
            }

            let saved_slot = std::mem::replace(&mut self.constslot, true);
            let ev = self.check_value(&mut fv, elem, false, false, false);
            self.constslot = saved_slot;
            if let NodeKind::ArrayLit {
                ref mut fill_val, ..
            } = self.ast.nodes[n].kind
            {
                *fill_val = Some(fv);
            }

            if elem.is_none() {
                self.no_untyped_empty_array(&ev, fv, "the array literal around it");
                elem = ev.ty;
            }
            if cnt != 0 {
                self.note_lit_elem(&mut deep, fv, &ev, elem);
            }
            note_elem_lit(&ev, &mut litelems, &mut litlo, &mut lithi, self);
            if wantcount >= 0 && cnt != wantcount {
                self.error(
                    n,
                    format!("fill count {} does not match array size {}", cnt, wantcount),
                );
            }
            if capacity >= 0 && cnt > capacity {
                self.error(
                    n,
                    format!(
                        "fill count {} exceeds the capacity of {}",
                        cnt,
                        self.type_str(expected.unwrap())
                    ),
                );
            }
            v.ty = if expected
                .is_some_and(|exp| matches!(self.ast.types[exp].kind, TypeKind::Array { .. }))
            {
                expected
            } else {
                Some(self.natural_array_type(elem.unwrap(), cnt, line, n))
            };
            let tr = self.temp_root();
            v.set(Some(tr), false, None, false);
            self.holder_from_lit(&mut v, &deep);
            v.litelems = litelems;
            v.litlo = litlo;
            v.lithi = lithi;
            return v;
        }

        if elems.is_empty() && elem.is_none() {
            v.emptyarr = true;
            v.ty = Some(
                self.ast
                    .array_of(self.ast.void_type, ArrayKind::Fixed, line, 0),
            );
            return v;
        }

        self.check_array_count(n, expected, elems.len() as i64);
        // Without a destination, elements join as branches do (§4.2, §6.4).
        let joins = elem.is_none();
        if joins {
            elem = self.variant_literals_adt(&elems);
        }
        let mut updated = Vec::with_capacity(elems.len());
        for mut e in elems {
            let saved_slot = std::mem::replace(&mut self.constslot, true);
            let widen = joins && self.is_numeric(elem) && !self.is_literal_node(e);
            let ev = self.check_value(&mut e, if widen { None } else { elem }, false, false, false);
            self.constslot = saved_slot;
            if widen {
                let joined = if self.is_numeric(ev.ty) {
                    self.unify_branch(elem, ev.ty, n, false)
                } else {
                    None
                };
                if joined.is_none_or(|j| j == self.ast.void_type) {
                    let (a, b) = (
                        self.type_str(elem.unwrap()),
                        self.type_str(ev.ty.unwrap_or(self.ast.void_type)),
                    );
                    self.error(
                        n,
                        format!("array elements have mismatched types: {a} vs {b}"),
                    );
                }
                elem = joined;
            }
            if elem.is_none() {
                self.no_untyped_empty_array(&ev, e, "the array literal around it");
                elem = ev.ty;
            }
            self.note_lit_elem(&mut deep, e, &ev, elem);
            note_elem_lit(&ev, &mut litelems, &mut litlo, &mut lithi, self);
            updated.push(e);
        }
        if let NodeKind::ArrayLit { ref mut elems, .. } = self.ast.nodes[n].kind {
            *elems = updated;
        }
        let elem_ty = elem.unwrap();
        if matches!(self.ast.types[elem_ty].kind, TypeKind::Void) {
            self.error(n, "cannot infer array element type");
        }
        let cnt = match &self.ast.nodes[n].kind {
            NodeKind::ArrayLit { elems, .. } => elems.len() as i64,
            _ => unreachable!(),
        };
        if wantcount >= 0 && cnt != wantcount {
            self.error(
                n,
                format!(
                    "{} element(s) do not fill {}",
                    cnt,
                    self.type_str(expected.unwrap())
                ),
            );
        }
        if capacity >= 0 && cnt > capacity {
            self.error(
                n,
                format!(
                    "{} element(s) exceed the capacity of {}",
                    cnt,
                    self.type_str(expected.unwrap())
                ),
            );
        }
        v.ty = if expected
            .is_some_and(|exp| matches!(self.ast.types[exp].kind, TypeKind::Array { .. }))
        {
            expected
        } else {
            Some(self.natural_array_type(elem_ty, cnt, line, n))
        };
        let tr = self.temp_root();
        v.set(Some(tr), false, None, false);
        self.holder_from_lit(&mut v, &deep);
        v.litelems = litelems;
        v.litlo = litlo;
        v.lithi = lithi;
        v
    }
}

fn note_elem_lit(ev: &Val, litelems: &mut bool, litlo: &mut i64, lithi: &mut i64, tc: &TypeCheck) {
    let (mut lo, mut hi) = (0, 0);
    if ev.litelems {
        lo = ev.litlo;
        hi = ev.lithi;
    } else if let Some((ilo, ihi)) = TypeCheck::int_consts(ev) {
        lo = ilo;
        hi = ihi;
    } else if tc.lit_float(ev) {
    } else {
        *litelems = false;
    }
    *litlo = (*litlo).min(lo);
    *lithi = (*lithi).max(hi);
}

impl TypeCheck<'_> {
    fn is_numeric(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| {
            matches!(
                self.ast.types[t].kind,
                TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }
            )
        })
    }

    /// A literal, negated or not, adapts to the elements around it.
    fn is_literal_node(&self, e: NodeId) -> bool {
        match &self.ast.nodes[e].kind {
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } => true,
            NodeKind::Unary { expr, .. } => self.is_literal_node(*expr),
            _ => false,
        }
    }

    /// The ADT whose variants the literals `elems` all are, as
    /// `[K.Drop {}, K.Drop {}]` is a `K[2]` (§4.2, §8.2).
    fn variant_literals_adt(&mut self, elems: &[NodeId]) -> Option<TypeId> {
        let mut adt: Option<TypeId> = None;
        for &e in elems {
            let a = if let Some(en) = self.variant_const_enum(e) {
                if !self.ast.enums[en].generics.is_empty() {
                    return None;
                }
                let line = self.ast.nodes[e].line;
                self.ast.enum_of(en, Vec::new(), false, line)
            } else {
                let NodeKind::StructLit { ty, .. } = self.ast.nodes[e].kind else {
                    return None;
                };
                let t = self.subst(ty);
                let TypeKind::Variant { adt: a, .. } = self.ast.types[t].kind else {
                    return None;
                };
                a
            };
            if !matches!(self.ast.types[a].kind, TypeKind::Enum { .. }) {
                return None;
            }
            match adt {
                Some(prev) if !self.same_adt(prev, a) => return None,
                Some(_) => {}
                None => adt = Some(a),
            }
        }
        adt
    }

    /// The enum `E` when `n` is `E.V`, a variant named without a payload.
    pub fn variant_const_enum(&mut self, n: NodeId) -> Option<EnumId> {
        let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind else {
            return None;
        };
        let NodeKind::Ident { name, ns } = self.ast.nodes[obj].kind.clone() else {
            return None;
        };
        let mut fb = None;
        if !self.ast.nodes[obj].expansion_error.is_empty()
            || self
                .lookup_var(&name, &ns, None)
                .is_some_and(|v| !self.block_type_hides_var(&name, v))
            || self.lookup_type_param(&name, &mut fb).is_some()
            || fb.is_some()
        {
            return None;
        }
        self.ast.lookup_enum(&name, &ns)
    }
}
