use crate::ast::*;
use crate::token::{IntStorage, TType};

use super::state::*;

pub fn implicit_int(from: IntStorage, to: IntStorage) -> bool {
    if from == IntStorage::Varint || to == IntStorage::Varint {
        return false;
    }
    if from == to {
        return true;
    }
    if int_bits(from) >= int_bits(to) {
        return false;
    }
    if is_unsigned(to) {
        is_unsigned(from)
    } else {
        true
    }
}

impl<'a> TypeCheck<'a> {
    pub fn fold_int(&mut self, op: TType, l: &Val, r: &Val, out: &mut Val, at: NodeId) {
        if l.ck != ConstKind::Int || r.ck != ConstKind::Int {
            return;
        }
        let Some(out_ty) = out.ty else { return };
        let TypeKind::PrimInt(s) = self.ast.types[out_ty].kind else {
            return;
        };
        if (op == TType::Div || op == TType::Mod) && r.ival == 0 {
            if r.constfrom.is_some() {
                return;
            }
            self.error(at, "constant division by zero");
        }
        let mut res = 0;
        if !fold_int_op(op, l.ival, r.ival, s, &mut res) {
            return;
        }
        out.ck = ConstKind::Int;
        out.ival = res;
        out.uns = s == IntStorage::U64 && res < 0;
        if l.constfrom.is_some() && r.constfrom.is_some() {
            self.rely_on_named(r, at);
        }
        out.constfrom = if l.constfrom.is_some() {
            l.constfrom
        } else {
            r.constfrom
        };
    }

    /// The operand a diagnostic about a constant is about: a computed constant
    /// (`-1 << k`) is named itself, while a literal operand is part of the
    /// expression it appears in.
    fn binary_operand(&self, at: NodeId, left: bool) -> NodeId {
        match self.ast.nodes[at].kind {
            // At the operand, or the range bound (§6.5), that does not fit.
            NodeKind::Binary { lhs, rhs, .. } | NodeKind::RangeExpr { lo: lhs, hi: rhs } => {
                if left { lhs } else { rhs }
            }
            _ => at,
        }
    }

    pub fn unify_numeric(
        &mut self,
        at: NodeId,
        op: TType,
        lv: &mut Val,
        rv: &mut Val,
        (lt, rt): (TypeId, TypeId),
        cmp: bool,
    ) -> Option<TypeId> {
        if is_int_t(&self.ast.types[lt]) && is_int_t(&self.ast.types[rt]) {
            if self.type_eq(lt, rt) {
                return Some(lt);
            }
            // A u64 comparison needs a named signed operand's non-negativity
            // (§6.1), not its exact initializer value as a literal.
            let nonneg_cmp = cmp
                && ((matches!(self.ast.types[lt].kind, TypeKind::PrimInt(IntStorage::U64))
                    && rv.nonneg
                    && rv.nonnegfrom.is_some())
                    || (matches!(self.ast.types[rt].kind, TypeKind::PrimInt(IntStorage::U64))
                        && lv.nonneg
                        && lv.nonnegfrom.is_some()));
            let (lconst, rconst) = (
                lv.ck == ConstKind::Int || lv.litint || lv.flexint,
                rv.ck == ConstKind::Int || rv.litint || rv.flexint,
            );
            let line = self.ast.nodes[at].line;
            if lv.r#unsized && !rv.r#unsized && !rconst {
                self.record_lit_adapt(lv, rt, line);
                return Some(rt);
            }
            if rv.r#unsized && !lv.r#unsized && !lconst {
                self.record_lit_adapt(rv, lt, line);
                return Some(lt);
            }
            let (lconst, rconst) = (lconst && !nonneg_cmp, rconst && !nonneg_cmp);
            if lconst && rconst {
                if lv.uns || rv.uns {
                    let neg = |x: &Val| {
                        if x.litint || x.flexint {
                            x.litlo < 0
                        } else {
                            !x.uns && x.ival < 0
                        }
                    };
                    if neg(lv) || neg(rv) {
                        if !self.unifytrial {
                            self.error(at, "constant operands have no common type (one is above i64.max, the other negative)");
                        }
                        return None;
                    }
                    return Some(self.ast.int_types[IntStorage::U64 as usize]);
                }
                return Some(self.ast.int_types[IntStorage::I64 as usize]);
            }
            let fits = |c: &Val, t: TypeId, ast: &Ast| -> bool {
                let TypeKind::PrimInt(s) = ast.types[t].kind else {
                    return false;
                };
                if c.flexint {
                    Self::flex_fits(c, s)
                } else if c.litint {
                    Self::consts_fit(c, s)
                } else {
                    fits_int_storage(c.ival, c.uns, s)
                }
            };
            if lconst {
                if !fits(lv, rt, self.ast) {
                    let msg = self.consts_no_fit(lv, rt);
                    if !self.unifytrial {
                        self.error(self.binary_operand(at, true), msg);
                    }
                    return None;
                }
                self.rely_on_named(lv, at);
                return Some(rt);
            }
            if rconst {
                if !fits(rv, lt, self.ast) {
                    let msg = self.consts_no_fit(rv, lt);
                    if !self.unifytrial {
                        self.error(self.binary_operand(at, false), msg);
                    }
                    return None;
                }
                self.rely_on_named(rv, at);
                return Some(lt);
            }
            let TypeKind::PrimInt(ls) = self.ast.types[lt].kind else {
                return None;
            };
            let TypeKind::PrimInt(rs) = self.ast.types[rt].kind else {
                return None;
            };
            if implicit_int(ls, rs) {
                return Some(rt);
            }
            if implicit_int(rs, ls) {
                return Some(lt);
            }
            if cmp {
                let is_u64 = |t: TypeId, ast: &Ast| {
                    matches!(ast.types[t].kind, TypeKind::PrimInt(IntStorage::U64))
                };
                if is_u64(lt, self.ast) != is_u64(rt, self.ast) {
                    let (sv, st) = if is_u64(lt, self.ast) {
                        (&mut *rv, rt)
                    } else {
                        (&mut *lv, lt)
                    };
                    let TypeKind::PrimInt(ss) = self.ast.types[st].kind else {
                        return None;
                    };
                    if !is_unsigned(ss) {
                        if sv.nonneg {
                            if self.unifytrial {
                                let mut d = sv.nonnegfrom;
                                while let Some(vd) = d {
                                    if self.ast.vardefs[vd].ref_write.is_some() {
                                        return None;
                                    }
                                    d = self.ast.vardefs[vd].nonneg_from;
                                }
                                return Some(self.ast.int_types[IntStorage::U64 as usize]);
                            }
                            let cmp = format!(
                                "comparing {} with {}",
                                self.type_str(lt),
                                self.type_str(rt)
                            );
                            if let Some(w) = self.rely_on_nonneg(sv, at, &cmp) {
                                let d = sv.nonnegfrom.unwrap();
                                let (d_name, w_name) =
                                    (&self.ast.vardefs[d].name, &self.ast.vardefs[w].name);
                                let rest = if w != d {
                                    format!(", which rests on {w_name}")
                                } else {
                                    String::new()
                                };
                                let rw_node = self.ast.vardefs[w].ref_write.unwrap();
                                let where_s = self.where_line(self.ast.nodes[rw_node].line);
                                // Reported at the later of the two places (§6.1).
                                if super::exprs_fit_bounds::src_before(
                                    self.ast.nodes[at].line,
                                    self.ast.nodes[rw_node].line,
                                ) {
                                    let at_s = self.where_line(self.ast.nodes[at].line);
                                    let msg =
                                        super::exprs_fit_bounds::nonneg_binding_msg(w_name, &at_s);
                                    self.error(self.bound_name(rw_node), msg);
                                } else {
                                    self.error(at, format!("{cmp} relies on {d_name} being non-negative{rest}, but a writable reference bound to {w_name} at {where_s} may make it negative (§4.4, §6.1); convert it with `as`"));
                                }
                            }
                            return Some(self.ast.int_types[IntStorage::U64 as usize]);
                        }
                        let (lt_s, rt_s) = (self.type_str(lt), self.type_str(rt));
                        if !self.unifytrial {
                            self.error(at, format!("comparing {lt_s} with {rt_s} needs the signed side to be known non-negative (a literal, .len/.cap, or a `let` bound to one); convert it with `as` otherwise"));
                        }
                        return None;
                    }
                }
            }
            let (op_name, lt_s, rt_s) = (op.name(), self.type_str(lt), self.type_str(rt));
            if !self.unifytrial {
                self.error(at, format!("operands of {op_name} have no common type: {lt_s} and {rt_s} (convert one with `as`)"));
            }
            return None;
        }
        if matches!(self.ast.types[lt].kind, TypeKind::PrimFloat { .. })
            && matches!(self.ast.types[rt].kind, TypeKind::PrimFloat { .. })
        {
            if self.type_eq(lt, rt) {
                return Some(lt);
            }
            let (wide, narrow) = if is_f32(&self.ast.types[lt]) {
                (&mut *rv, lt)
            } else {
                (&mut *lv, rt)
            };
            if self.lit_float(wide) {
                let line = self.ast.nodes[at].line;
                self.record_lit_adapt(wide, narrow, line);
                self.rely_on_named(wide, at);
                return Some(narrow);
            }
            return Some(self.ast.flt_types[1]);
        }
        if matches!(self.ast.types[lt].kind, TypeKind::PrimFloat { .. })
            && is_int_t(&self.ast.types[rt])
        {
            return Some(lt);
        }
        if is_int_t(&self.ast.types[lt])
            && matches!(self.ast.types[rt].kind, TypeKind::PrimFloat { .. })
        {
            return Some(rt);
        }
        None
    }

    pub fn retype_operand(&mut self, n: &mut NodeId, v: &mut Val, ct: TypeId) {
        let t = self.load_type(v.ty.unwrap());
        if matches!(self.ast.types[ct].kind, TypeKind::PrimFloat { .. })
            && is_int_t(&self.ast.types[t])
        {
            self.to_float(n, t, ct);
        } else {
            if v.litfloat && !self.type_eq(v.ty.unwrap(), ct) {
                self.retype_flex(n, ct);
            } else if v.flexint && !self.type_eq(v.ty.unwrap(), ct) {
                self.retype_flex_int(*n, ct);
            } else if v.litint && !self.type_eq(v.ty.unwrap(), ct) {
                self.retype_branches(*n, ct);
            }
            self.ast.nodes[*n].expr_type = Some(ct);
        }
        self.retype_val(v, ct);
    }

    pub fn retype_operands(
        &mut self,
        left: &mut NodeId,
        right: &mut NodeId,
        lv: &mut Val,
        rv: &mut Val,
        ct: TypeId,
    ) {
        self.retype_operand(left, lv, ct);
        self.retype_operand(right, rv, ct);
    }

    pub fn retype_val(&mut self, v: &mut Val, ct: TypeId) {
        let loaded = self.load_type(v.ty.unwrap());
        if matches!(self.ast.types[ct].kind, TypeKind::PrimFloat { .. })
            && is_int_t(&self.ast.types[loaded])
        {
            self.int_to_float(v, ct);
        } else {
            v.ty = Some(ct);
        }
    }

    pub fn check_ref_identity(&mut self, b: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let (op, mut left, mut right) = match self.ast.nodes[b].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        let mut lv = self.check_v(left, None);
        if lv.lvalue && !lv.ty.is_some_and(|t| is_ref_or_slice(&self.ast.types[t])) {
            left = self.auto_ref(left, &mut lv, false);
            self.record_val(left, &lv);
        }
        let mut rv = self.check_v(right, None);
        if rv.lvalue && !rv.ty.is_some_and(|t| is_ref_or_slice(&self.ast.types[t])) {
            right = self.auto_ref(right, &mut rv, false);
        }
        self.ast.nodes[left].expr_type = lv.ty;
        self.ast.nodes[right].expr_type = rv.ty;
        if let NodeKind::Binary {
            lhs: ref mut l_ref,
            rhs: ref mut r_ref,
            ..
        } = self.ast.nodes[b].kind
        {
            *l_ref = left;
            *r_ref = right;
        }
        let is_ref = |v: &Val, ast: &Ast| {
            v.isnull
                || v.ty
                    .is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Ref { .. }))
        };
        if !is_ref(&lv, self.ast) || !is_ref(&rv, self.ast) {
            let (lt_s, rt_s) = (
                lv.ty.map_or("?".to_string(), |t| self.type_str(t)),
                rv.ty.map_or("?".to_string(), |t| self.type_str(t)),
            );
            self.error(
                b,
                format!(
                    "{} compares references by address; got {lt_s} and {rt_s}",
                    op.name()
                ),
            );
        }
        if !lv.isnull && !rv.isnull {
            let TypeKind::Ref { sub: l_sub, .. } = self.ast.types[lv.ty.unwrap()].kind else {
                unreachable!()
            };
            let TypeKind::Ref { sub: r_sub, .. } = self.ast.types[rv.ty.unwrap()].kind else {
                unreachable!()
            };
            if !self.type_eq(l_sub, r_sub) {
                let (lt_s, rt_s) = (self.type_str(lv.ty.unwrap()), self.type_str(rv.ty.unwrap()));
                self.error(
                    b,
                    format!(
                        "{} needs references to the same type, got {lt_s} and {rt_s}",
                        op.name()
                    ),
                );
            }
        }
        self.curdst = saved_dst;
        Val {
            ty: Some(self.ast.bool_type),
            ..Default::default()
        }
    }

    pub fn check_logical(&mut self, b: NodeId) -> Val {
        let (op, lhs, rhs) = match self.ast.nodes[b].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        self.check_cond(lhs);
        let snap = self.save_flow();
        self.narrow_cond(lhs, op == TType::AndAnd);
        let mid = self.save_flow();
        self.check_cond(rhs);

        self.ast.nodes[b].right_kills.clear();
        let mut mayassign = Vec::new();
        for e in &mid.locals {
            if !self.in_scope(e.var, e.index) {
                continue;
            }
            if e.state.narrowed.is_some() && self.ast.vardefs[e.var].narrowed.is_none() {
                self.ast.nodes[b].right_kills.push(e.var);
            }
            if self.ast.vardefs[e.var].maybe_assigned {
                mayassign.push(e.var);
            }
        }
        for &(gv, gn) in &mid.globals {
            if gn != 0 && self.ast.vardefs[gv].narrowed.is_none() {
                self.ast.nodes[b].right_kills.push(gv);
            }
        }
        let rightkills = self.cur.kills.clone();
        self.restore_flow(&snap);
        self.cur.kills.retain(|k| {
            rightkills
                .iter()
                .any(|l| l.container == k.container && l.base == k.base && l.path == k.path)
        });
        for &kv in &self.ast.nodes[b].right_kills {
            self.ast.vardefs[kv].narrowed = None;
        }
        for v in mayassign {
            self.ast.vardefs[v].maybe_assigned = true;
        }
        Val {
            ty: Some(self.ast.bool_type),
            ..Default::default()
        }
    }

    pub fn check_binary_result(&mut self, b: NodeId, lv: &mut Val, rv: &mut Val) -> Val {
        let (op, mut l, mut r) = match self.ast.nodes[b].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        self.no_untyped_empty_array(lv, l, op.name());
        self.no_untyped_empty_array(rv, r, op.name());
        let mut lt = self.load_type(lv.ty.unwrap());
        let mut rt = self.load_type(rv.ty.unwrap());
        if self.class_of(lt) == SizeClass::Root || self.class_of(rt) == SizeClass::Root {
            self.error(
                b,
                "root owners do not support value operators; operate on their fields instead",
            );
        }
        let numeric = |t: TypeId, ast: &Ast| {
            is_int_t(&ast.types[t]) || matches!(ast.types[t].kind, TypeKind::PrimFloat { .. })
        };
        // An operand that never produces a value imposes no numeric width.
        if self.ast.nodes[l].no_value && numeric(rt, self.ast) {
            lt = rt;
            *lv = Val {
                ty: Some(lt),
                ..Default::default()
            };
        }
        if self.ast.nodes[r].no_value && numeric(lt, self.ast) {
            rt = lt;
            *rv = Val {
                ty: Some(rt),
                ..Default::default()
            };
        }
        if op == TType::Eq || op == TType::Neq {
            if lv.isnull || rv.isnull {
                let (other_node, other) = if lv.isnull { (r, rt) } else { (l, lt) };
                let narrowed_opt = if let NodeKind::Ident { .. } = self.ast.nodes[other_node].kind
                    && let Some(vd) = self.ast.nodes[other_node].vdef
                {
                    self.ast.vardefs[vd]
                        .ty
                        .is_some_and(|t| is_optional(&self.ast.types[t]))
                } else {
                    false
                };
                if !is_optional(&self.ast.types[other])
                    && !narrowed_opt
                    && !(lv.isnull && rv.isnull)
                {
                    let ts = self.type_str(other);
                    self.error(b, format!("only optionals compare against null, not {ts}"));
                }
                return Val {
                    ty: Some(self.ast.bool_type),
                    ..Default::default()
                };
            }
            if !numeric(lt, self.ast) || !numeric(rt, self.ast) {
                if matches!(
                    self.ast.types[lt].kind,
                    TypeKind::Fn { .. } | TypeKind::Void
                ) {
                    self.error(b, "these values cannot be compared");
                }
                let elem_of = |t: TypeId, ast: &Ast| match ast.types[t].kind {
                    TypeKind::Slice { sub } | TypeKind::Array { sub, .. } => Some(sub),
                    _ => None,
                };
                if !self.type_eq(lt, rt)
                    && elem_of(lt, self.ast).is_some()
                    && elem_of(rt, self.ast).is_some()
                    && self.type_eq(
                        elem_of(lt, self.ast).unwrap(),
                        elem_of(rt, self.ast).unwrap(),
                    )
                {
                    if !matches!(self.ast.types[lt].kind, TypeKind::Slice { .. }) {
                        l = self.whole_slice(l);
                        if let NodeKind::Binary {
                            lhs: ref mut lo, ..
                        } = self.ast.nodes[b].kind
                        {
                            *lo = l;
                        }
                        *lv = self.operand(l);
                        lt = self.load_type(lv.ty.unwrap());
                    }
                    if !matches!(self.ast.types[rt].kind, TypeKind::Slice { .. }) {
                        r = self.whole_slice(r);
                        if let NodeKind::Binary {
                            rhs: ref mut ro, ..
                        } = self.ast.nodes[b].kind
                        {
                            *ro = r;
                        }
                    }
                    *rv = self.operand(r);
                    rt = self.load_type(rv.ty.unwrap());
                }
                if !self.top_const_eq(lt, rt) {
                    let (lts, rts) = (self.type_str(lt), self.type_str(rt));
                    self.error(
                        b,
                        format!("== requires operands of the same type, got {lts} and {rts}"),
                    );
                }
                return Val {
                    ty: Some(self.ast.bool_type),
                    ..Default::default()
                };
            }
        }
        if matches!(
            op,
            TType::Plus | TType::Minus | TType::Mul | TType::Div | TType::Mod
        ) && (!numeric(lt, self.ast) || !numeric(rt, self.ast))
        {
            if self.type_eq(lt, rt) && self.elementwise_ok(lt) {
                return Val {
                    ty: Some(lt),
                    ..Default::default()
                };
            }
            if (op == TType::Mul || op == TType::Div)
                && numeric(lt, self.ast) != numeric(rt, self.ast)
            {
                let aggregate = if numeric(lt, self.ast) { rt } else { lt };
                if let Some(scalar) = self.elementwise_scalar_type(aggregate) {
                    let (sn, sv) = if numeric(lt, self.ast) {
                        (&mut l, lv)
                    } else {
                        (&mut r, rv)
                    };
                    let mut fitted = sv.clone();
                    self.must_fit(&mut fitted, *sn, scalar);
                    self.retype_operand(sn, sv, scalar);
                    if let NodeKind::Binary {
                        lhs: ref mut lo,
                        rhs: ref mut ro,
                        ..
                    } = self.ast.nodes[b].kind
                    {
                        *lo = l;
                        *ro = r;
                    }
                    return Val {
                        ty: Some(aggregate),
                        ..Default::default()
                    };
                }
            }
            let (lts, rts) = (self.type_str(lt), self.type_str(rt));
            self.error(
                b,
                format!(
                    "operator {} cannot be applied to {lts} and {rts}",
                    op.name()
                ),
            );
        }
        let mut ct = None;
        let v = self.numeric_binary(b, lv.clone(), rv.clone(), &mut ct, false);
        self.judge_binary_casts(b, (l, r), lv, rv, &v, ct);
        v
    }
}
