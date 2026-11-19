use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::diag::Line;
use crate::token::ArrayKind;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn holder_root_of(&mut self, v: &Val) -> Option<VarDefId> {
        self.contents_of(v).root(&self.ast.vardefs)
    }

    pub fn check_accessor_owner(
        &mut self,
        at: NodeId,
        owner: Option<TypeId>,
        t: TypeId,
        lit: Option<NodeId>,
        name_at: Option<Line>,
    ) {
        let owner = match owner {
            Some(o) => o,
            None => return,
        };
        let owned = match (lit, &self.ast.types[owner].kind) {
            (Some(lit_node), TypeKind::Variant { adt, variant, .. }) => {
                // A variant literal carries its variant and enum instance.
                let (adt, variant) = (*adt, *variant);
                let lit_var = self.ast.nodes[lit_node].variant;
                let lit_einst = self.ast.nodes[lit_node].einst;
                let (Some(lv), Some(ov), Some(le), TypeKind::Enum { args, .. }) =
                    (lit_var, variant, lit_einst, &self.ast.types[adt].kind)
                else {
                    unreachable!()
                };
                lv == ov && {
                    let args_clone = args.clone();
                    let einst_args = self.ast.enuminsts[le].args.clone();
                    self.type_args_eq(&args_clone, &einst_args)
                }
            }
            _ => {
                let plain = self.ast.plain_of(t);
                self.type_eq(plain, owner)
            }
        };
        if !owned {
            let ostr = self.type_str(owner);
            let tstr = self.type_str(t);
            let msg = format!("const for accessor belongs to {ostr}, not {tstr}");
            match name_at {
                Some(l) => self.error_line(l, msg),
                None => self.error(at, msg),
            }
        }
    }

    pub fn resolve_member_lvalue(&mut self, lv: &mut LVal, d: NodeId) {
        let d_name = match &self.ast.nodes[d].kind {
            NodeKind::Dot { name, .. } => name.clone(),
            _ => unreachable!(),
        };
        let t = lv.ty.expect("a checked lvalue has a type");
        if matches!(self.ast.types[t].kind, TypeKind::Struct { .. }) {
            let inst_id = self.get_struct_inst(t);
            let st_id = self.ast.structinsts[inst_id].st;
            let is_root = self.ast.structs[st_id].is_root;
            let fields = self.ast.structs[st_id].fields.clone();
            let ftypes = self.ast.structinsts[inst_id].ftypes.clone();
            let in_frame = if is_root {
                true
            } else {
                self.fields_in_frame(d)
            };
            let mut found = None;
            for (i, f) in fields.iter().enumerate() {
                if f.is_pad || f.name != d_name {
                    continue;
                }
                if let Some(ftype) = ftypes[i] {
                    found = Some((i, f.clone(), ftype));
                }
                break;
            }
            if let Some((i, f, ftype)) = found {
                self.ast.nodes[d].field_idx = i as i32;
                if self.ast.types[t].cq {
                    lv.prov.writable = false;
                    lv.prov.const_path = true;
                }
                lv.letbound = f.is_const;
                lv.letname = f.name.clone();
                lv.ty = Some(ftype);
                lv.var = None;
                lv.fromstorage = true;
                lv.isslot = true;
                lv.fotail = in_frame && self.class_of(ftype) == SizeClass::Resizable;
                lv.isvarint = is_varint_t(&self.ast.types[ftype]);
                if is_root {
                    let parent = lv.prov.roots.clone();
                    let proj = self.project_roots(&parent, t, i as i32);
                    lv.prov.roots.take_alts(&proj);
                }
                return;
            }
            if self.ast.structs[st_id].broken {
                self.abandon();
            }
            let st_name = &self.ast.structs[st_id].name;
            self.error(d, format!("struct {st_name} has no field {d_name}"));
        }
        if matches!(self.ast.types[t].kind, TypeKind::Variant { .. }) {
            let (adt, variant_idx) = match self.ast.types[t].kind {
                TypeKind::Variant { adt, variant, .. } => (adt, variant),
                _ => unreachable!(),
            };
            let einst_id = self.get_enum_inst(adt);
            let en_id = self.ast.enuminsts[einst_id].en;
            let vi = variant_idx.unwrap_or(0);
            let fields = self.ast.enums[en_id].variants[vi].fields.clone();
            let ftypes = self.ast.enuminsts[einst_id].vftypes[vi].clone();
            let mut found = None;
            for (i, f) in fields.iter().enumerate() {
                if f.is_pad || f.name != d_name {
                    continue;
                }
                if let Some(ftype) = ftypes[i] {
                    found = Some((i, f.clone(), ftype));
                }
                break;
            }
            if let Some((i, f, ftype)) = found {
                self.ast.nodes[d].field_idx = i as i32;
                if self.ast.types[t].cq {
                    lv.prov.writable = false;
                    lv.prov.const_path = true;
                }
                lv.letbound = f.is_const;
                lv.letname = f.name.clone();
                lv.ty = Some(ftype);
                lv.var = None;
                lv.fromstorage = true;
                lv.isslot = true;
                lv.fotail = false;
                lv.isvarint = is_varint_t(&self.ast.types[ftype]);
                return;
            }
            let en_name = &self.ast.enums[en_id].name;
            let var_name = &self.ast.enums[en_id].variants[vi].name;
            self.error(
                d,
                format!("variant {en_name}.{var_name} has no field {d_name}"),
            );
        }
        let tstr = self.type_str(t);
        self.error(d, format!("no field access on a value of type {tstr}"));
    }

    pub fn is_own_local(&self, n: NodeId) -> bool {
        self.local_of_frames(n, self.frames.len().saturating_sub(1))
    }

    /// A local of a frame the `return` being checked exits (§7.3, §7.6).
    pub fn is_returned_local(&self, n: NodeId) -> bool {
        let from = self.retframe.unwrap_or(self.frames.len().saturating_sub(1));
        self.local_of_frames(n, from)
    }

    fn local_of_frames(&self, n: NodeId, from: usize) -> bool {
        if let NodeKind::Ident { .. } = self.ast.nodes[n].kind
            && let Some(vd) = self.ast.nodes[n].vdef
        {
            let v = &self.ast.vardefs[vd];
            if self.frames.is_empty() {
                return !v.is_global && v.owner_spec.is_none();
            }
            return !v.is_global && self.frames[from..].iter().any(|f| f.spec == v.owner_spec);
        }
        false
    }

    pub fn check_inferred_result(&mut self, n: &mut NodeId, tspec: FnSpecId) -> Val {
        if self.user_ref_of(*n) {
            let v = self.check_v(*n, None);
            self.ast.nodes[*n].expr_type = v.ty;
            if self.is_non_fixed_ref(&v) {
                let child = match self.ast.nodes[*n].kind {
                    NodeKind::Unary { expr, .. } => expr,
                    _ => *n,
                };
                if !self.is_returned_local(child) {
                    let what = self.expr_str(child);
                    self.warn(
                        *n,
                        format!("redundant &: {what} is returned by reference without it (§4.1)"),
                    );
                }
            }
            return v;
        }
        let mut v = self.check_value(n, None, false, false, true);
        if self.is_untyped_empty_array(v.ty) {
            self.error(*n, "cannot infer the element type of []: an omitted result type is taken from the value returned (§7.1); declare the function's result type");
        }
        if self.is_non_fixed_lvalue(&v) && !self.is_returned_local(*n) {
            *n = self.auto_ref(*n, &mut v, true);
        }
        if let NodeKind::Call { .. } = self.ast.nodes[*n].kind
            && let Some(ci) = &self.ast.nodes[*n].call_info
            && ci.ret_types.len() > 1
        {
            return v;
        }
        if let Some(vt) = v.ty {
            self.no_rel_ref_copy(*n, vt, 0, None, None);
        }
        if self.reachable && self.is_non_fixed_ref(&v) {
            let dies = v.prov.roots.any(|a| {
                (a.root.is_some() && self.ast.vardefs[a.root.unwrap()].owner_spec == Some(tspec))
                    || self.is_temp(a.root)
            });
            if dies {
                let what = self.expr_str(*n);
                self.error(*n, format!("{what} is not fixed-size and is not copied implicitly (§4.1), and its storage does not outlive this function: return copy({what})"));
            }
        }
        v
    }

    pub fn whole_slice(&mut self, n: NodeId) -> NodeId {
        let line = self.ast.nodes[n].line;
        let se = self.ast.new_node(
            NodeKind::SliceExpr {
                obj: n,
                lo: None,
                hi: None,
                lo_from_end: false,
                hi_from_end: false,
            },
            line,
        );
        self.ast.nodes[se].cmp_view = true;
        se
    }

    pub fn check_value(
        &mut self,
        n: &mut NodeId,
        expected: Option<TypeId>,
        callsite: bool,
        branchcopy: bool,
        inferred: bool,
    ) -> Val {
        let orig = *n;
        let mut v = self.check_v(*n, expected);
        if !callsite {
            let exp = if expected.is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Void))
            {
                expected
            } else {
                None
            };
            self.judge_cast_at(orig, exp, &v);
        }
        if let NodeKind::Call { .. } = self.ast.nodes[*n].kind
            && let Some(ci) = &self.ast.nodes[*n].call_info
            && ci.builtin == BuiltinKind::Default as i32
            && v.ty
                .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Array { .. }))
            && let Some(dinit) = ci.default_init
            && matches!(self.ast.nodes[dinit].kind, NodeKind::StructLit { .. })
        {
            *n = dinit;
        }
        let dt = if expected.is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Void)) {
            expected
        } else {
            self.decayed_type(&v)
        };
        let refcopy = branchcopy
            && self.user_ref_of(*n)
            && v.ty.is_some_and(|t| is_plain_ref(&self.ast.types[t]))
            && !self.keeps_ref(&v, dt)
            && dt.is_some_and(|t| self.class_of(t) == SizeClass::Fixed);
        if refcopy && self.argpath != Some(*n) {
            self.ref_copy_warning(*n);
        }
        let mut copied = Val::default();
        if expected.is_none()
            || expected.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Void))
        {
            if branchcopy {
                self.check_branch_copy(&v, *n, dt, &mut copied);
            }
            if !inferred || !self.is_non_fixed_ref(&v) {
                v = self.decay_ref(&v);
            }
        } else if let Some(exp) = expected {
            if !callsite
                && matches!(self.ast.types[exp].kind, TypeKind::Ref { .. })
                && self.user_ref_of(*n)
            {
                let child = match self.ast.nodes[*n].kind {
                    NodeKind::Unary { expr, .. } => expr,
                    _ => *n,
                };
                let what = self.expr_str(child);
                self.warn(
                    *n,
                    format!("redundant &: {what} binds by reference here without it (§4.1)"),
                );
            }
            if self.binds_ref(&v, expected) {
                *n = self.auto_ref(*n, &mut v, !self.ast.types[exp].cq);
            }
            if branchcopy {
                self.check_branch_copy(&v, *n, expected, &mut copied);
            } else {
                self.require_copyable(&v, *n, exp);
            }
            if !self.keeps_ref(&v, expected) {
                v = self.decay_ref(&v);
            }
            let from = self.load_type(v.ty.unwrap());
            let litfloat = v.litfloat;
            self.must_fit(&mut v, *n, exp);
            self.no_rel_ref_copy(*n, exp, 0, None, None);
            if self.reachable && matches!(self.ast.types[exp].kind, TypeKind::PrimFloat { .. }) {
                if is_int_t(&self.ast.types[from]) {
                    self.to_float(n, from, exp);
                } else if litfloat && !self.type_eq(from, exp) {
                    self.retype_flex(n, exp);
                }
            }
        }
        if refcopy && self.argpath == Some(*n) {
            copied.refcopies.push(*n);
        }
        if !callsite {
            self.check_pool_store(v.ty, *n);
        }
        v.storagebranches = copied.storagebranches;
        v.implicitcopy = copied.implicitcopy;
        v.refcopies = copied.refcopies;
        self.ast.nodes[*n].expr_type = v.ty;
        self.record_val(*n, &v);
        self.record_resource_borrowers(*n);
        v
    }

    pub fn check_value_at(
        &mut self,
        n: &mut NodeId,
        expected: Option<TypeId>,
        d: Dest,
        callsite: bool,
    ) -> Val {
        let saved_dst = std::mem::replace(&mut self.curdst, d);
        let v = self.check_value(n, expected, callsite, false, false);
        self.curdst = saved_dst;
        v
    }

    pub fn operand(&mut self, n: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let cv = self.check_v(n, None);
        let mut v = self.decay_ref(&cv);
        self.ast.nodes[n].expr_type = v.ty;
        if let Some(t) = v.ty
            && is_index_t(&self.ast.types[t])
        {
            v.ty = Some(self.ast.no_index(t));
        }
        self.curdst = saved_dst;
        v
    }

    pub fn must_fit(&mut self, v: &mut Val, n: NodeId, dt: TypeId) {
        self.must_fit_at(v, n, dt, n);
    }

    pub fn must_fit_store(&mut self, v: &mut Val, n: NodeId, dt: TypeId, store: NodeId) {
        self.must_fit_at(v, n, dt, store);
        self.check_pool_store(v.ty, store);
    }

    fn must_fit_at(&mut self, v: &mut Val, n: NodeId, dt: TypeId, pool_at: NodeId) {
        let saved_rec = self.recordingrelative;
        self.recordingrelative = true;
        let vt_opt = self.decayed_type(v);
        if let Some(vt) = vt_opt
            && let TypeKind::Array {
                akind: ArrayKind::Fixed,
                ..
            } = self.ast.types[vt].kind
        {
            let sz = self.array_size(vt);
            self.check_array_count(n, Some(dt), sz);
        }
        if !self.reachable {
            self.recordingrelative = saved_rec;
            return;
        }
        self.fitfail.clear();
        self.fitnode = Some(n);
        let from = self.load_type(v.ty.unwrap());
        if self.fits_at(v, dt) {
            if is_int_t(&self.ast.types[dt]) && !self.type_eq(from, dt) {
                self.rely_on_named(v, n);
                if v.flexint && !is_varint_t(&self.ast.types[dt]) {
                    self.retype_flex_int(n, dt);
                }
            } else if is_f32(&self.ast.types[dt])
                && matches!(self.ast.types[from].kind, TypeKind::PrimFloat { .. })
                && !is_f32(&self.ast.types[from])
            {
                self.rely_on_named(v, n);
            }
        } else {
            if self.mentions_unknown(dt) || v.ty.is_some_and(|t| self.mentions_unknown(t)) {
                self.abandon();
            }
            self.check_pool_transfer(v.ty, dt, pool_at);
            if !self.fitfail.is_empty() {
                let ff = self.fitfail.clone();
                self.error(n, ff);
            }
            let got = if matches!(self.ast.types[dt].kind, TypeKind::Ref { .. }) {
                self.storage_type(v)
            } else {
                v.ty
            };
            let mut hint = String::new();
            let v_ty = v.ty.unwrap();
            if is_int_t(&self.ast.types[v_ty]) && is_int_t(&self.ast.types[dt]) {
                hint = " (narrowing and sign changes require an explicit `as`)".to_string();
            } else if matches!(self.ast.types[v_ty].kind, TypeKind::PrimFloat { .. })
                && is_int_t(&self.ast.types[dt])
            {
                hint = " (a float converts to an integer only with an explicit `as`)".to_string();
            } else if matches!(self.ast.types[v_ty].kind, TypeKind::PrimFloat { .. })
                && !is_f32(&self.ast.types[v_ty])
                && is_f32(&self.ast.types[dt])
            {
                hint = " (f64 to f32 requires an explicit `as f32` to round the value)".to_string();
                if let NodeKind::Call { .. } = self.ast.nodes[n].kind
                    && let Some(ci) = &self.ast.nodes[n].call_info
                    && let Some(spec) = ci.spec
                    && !self.ast.fnspecs[spec].bindings.is_empty()
                {
                    hint.push_str("; this generic call has committed to f64; choose f32 before a typed argument, explicit type argument or overload commits the computation");
                }
            }
            let exp_str = self.type_str(dt);
            let got_str = got.map_or("void".to_string(), |g| self.type_str(g));
            self.error(
                n,
                format!("expected a value of type {exp_str}, got {got_str}{hint}"),
            );
        }
        self.recordingrelative = saved_rec;
    }
}
