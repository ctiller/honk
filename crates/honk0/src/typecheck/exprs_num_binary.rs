use crate::ast::*;
use crate::token::{IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn decided_comparison(&mut self, b: NodeId, lv: &Val, rv: &Val, lt: TypeId, rt: TypeId) {
        let isk = |v: &Val| v.ck == ConstKind::Int && !v.uns && !v.r#unsized;
        if isk(lv) == isk(rv) || self.in_generic_code() {
            return;
        }
        let NodeKind::Binary { mut op, .. } = self.ast.nodes[b].kind else {
            return;
        };
        if isk(lv) {
            op = match op {
                TType::Lt => TType::Gt,
                TType::Gt => TType::Lt,
                TType::LtEq => TType::GtEq,
                _ => TType::LtEq,
            };
        }
        let xt = if isk(lv) { rt } else { lt };
        let k = if isk(lv) { lv.ival } else { rv.ival };
        let TypeKind::PrimInt(s) = self.ast.types[xt].kind else {
            return;
        };
        if s == IntStorage::Varint {
            return;
        }
        let (lo, hi) = int_range(s);
        let hiknown = s != IntStorage::U64;
        let r = match op {
            TType::Lt => {
                if lo >= k {
                    0
                } else if hiknown && hi < k {
                    1
                } else {
                    -1
                }
            }
            TType::LtEq => {
                if lo > k {
                    0
                } else if hiknown && hi <= k {
                    1
                } else {
                    -1
                }
            }
            TType::Gt => {
                if lo > k {
                    1
                } else if hiknown && hi <= k {
                    0
                } else {
                    -1
                }
            }
            TType::GtEq => {
                if lo >= k {
                    1
                } else if hiknown && hi < k {
                    0
                } else {
                    -1
                }
            }
            _ => -1,
        };
        if r < 0 {
            return;
        }
        let xt_s = self.type_str(xt);
        let r_s = if r != 0 { "true" } else { "false" };
        let rng = if hiknown {
            format!("{lo} to {hi}")
        } else {
            format!("{lo} or more")
        };
        self.warn(
            b,
            format!("comparison is always {r_s}: {xt_s} values are {rng}"),
        );
    }

    fn retype_binary_ops(
        &mut self,
        b: NodeId,
        lv: &mut Val,
        rv: &mut Val,
        ct: TypeId,
        trial: bool,
    ) {
        if trial {
            self.retype_val(lv, ct);
            self.retype_val(rv, ct);
        } else {
            let (mut l, mut r) = match self.ast.nodes[b].kind {
                NodeKind::Binary { lhs, rhs, .. } => (lhs, rhs),
                _ => return,
            };
            self.retype_operands(&mut l, &mut r, lv, rv, ct);
            if let NodeKind::Binary {
                lhs: ref mut lo,
                rhs: ref mut ro,
                ..
            } = self.ast.nodes[b].kind
            {
                *lo = l;
                *ro = r;
            }
        }
    }

    fn fold_bin_int(
        &mut self,
        b: NodeId,
        op: TType,
        lv: &Val,
        rv: &Val,
        v: &mut Val,
        (trial, shift): (bool, bool),
    ) -> bool {
        if trial
            && lv.ck == ConstKind::Int
            && rv.ck == ConstKind::Int
            && (op == TType::Div || op == TType::Mod)
            && rv.ival == 0
            && rv.constfrom.is_none()
        {
            return false;
        }
        self.fold_int(op, lv, rv, v, b);
        if v.ck != ConstKind::Int
            && let Some((llo, lhi)) = Self::flex_consts(lv)
        {
            if shift {
                v.flexint = true;
                v.litlo = llo;
                v.lithi = lhi;
            } else if (lv.flexint || rv.flexint)
                && let Some((rlo, rhi)) = Self::flex_consts(rv)
            {
                v.flexint = true;
                v.litlo = llo.min(rlo);
                v.lithi = lhi.max(rhi);
            }
            if !trial {
                self.ast.nodes[b].flex_int = v.flexint;
            }
        }
        true
    }

    pub fn numeric_binary(
        &mut self,
        b: NodeId,
        mut lv: Val,
        mut rv: Val,
        ct: &mut Option<TypeId>,
        trial: bool,
    ) -> Val {
        let NodeKind::Binary { op, .. } = self.ast.nodes[b].kind else {
            unreachable!()
        };
        let lt = self.load_type(lv.ty.unwrap());
        let rt = self.load_type(rv.ty.unwrap());
        let (prev_ut, prev_lr) = (self.unifytrial, self.litrecord);
        self.unifytrial = self.unifytrial || trial;
        self.litrecord = self.litrecord && !trial;
        *ct = None;

        let res = (|| -> Val {
            match op {
                TType::Lt | TType::Gt | TType::LtEq | TType::GtEq => {
                    *ct = self.unify_numeric(b, op, &mut lv, &mut rv, (lt, rt), true);
                    let Some(common) = *ct else {
                        if !trial {
                            let (lts, rts) = (self.type_str(lt), self.type_str(rt));
                            self.error(b, format!("ordering comparison requires numeric operands, got {lts} and {rts}"));
                        }
                        return Val::default();
                    };
                    self.retype_binary_ops(b, &mut lv, &mut rv, common, trial);
                    if !trial {
                        self.decided_comparison(b, &lv, &rv, lt, rt);
                    }
                    Val {
                        ty: Some(self.ast.bool_type),
                        ..Default::default()
                    }
                }
                TType::Eq | TType::Neq => {
                    *ct = self.unify_numeric(b, op, &mut lv, &mut rv, (lt, rt), true);
                    let Some(common) = *ct else {
                        return Val::default();
                    };
                    self.retype_binary_ops(b, &mut lv, &mut rv, common, trial);
                    Val {
                        ty: Some(self.ast.bool_type),
                        ..Default::default()
                    }
                }
                TType::Shl | TType::Shr => {
                    if !is_int_t(&self.ast.types[lt]) || !is_int_t(&self.ast.types[rt]) {
                        if !trial {
                            let (lts, rts) = (self.type_str(lt), self.type_str(rt));
                            self.error(
                                b,
                                format!("shift requires integer operands, got {lts} and {rts}"),
                            );
                        }
                        return Val::default();
                    }
                    let res_ty = if lv.ck == ConstKind::Int {
                        self.ast.int_types[if lv.uns {
                            IntStorage::U64 as usize
                        } else {
                            IntStorage::I64 as usize
                        }]
                    } else {
                        lt
                    };
                    *ct = Some(res_ty);
                    let mut v = Val {
                        ty: Some(res_ty),
                        ..Default::default()
                    };
                    if !trial && let NodeKind::Binary { lhs, .. } = self.ast.nodes[b].kind {
                        self.ast.nodes[lhs].expr_type = v.ty;
                    }
                    lv.ty = v.ty;
                    if !self.fold_bin_int(b, op, &lv, &rv, &mut v, (trial, true)) {
                        return Val::default();
                    }
                    v
                }
                TType::BitAnd | TType::BitOr | TType::Xor => {
                    if !is_int_t(&self.ast.types[lt]) || !is_int_t(&self.ast.types[rt]) {
                        if !trial {
                            let (lts, rts) = (self.type_str(lt), self.type_str(rt));
                            self.error(b, format!("bitwise operator requires integer operands, got {lts} and {rts}"));
                        }
                        return Val::default();
                    }
                    *ct = self.unify_numeric(b, op, &mut lv, &mut rv, (lt, rt), false);
                    let Some(common) = *ct else {
                        return Val::default();
                    };
                    self.retype_binary_ops(b, &mut lv, &mut rv, common, trial);
                    let mut v = Val {
                        ty: Some(common),
                        ..Default::default()
                    };
                    if !self.fold_bin_int(b, op, &lv, &rv, &mut v, (trial, false)) {
                        return Val::default();
                    }
                    v
                }
                TType::Plus | TType::Minus | TType::Mul | TType::Div | TType::Mod => {
                    *ct = self.unify_numeric(b, op, &mut lv, &mut rv, (lt, rt), false);
                    let Some(common) = *ct else {
                        return Val::default();
                    };
                    let literal = |x: &Val, t: TypeId, tc: &TypeCheck| {
                        is_int_t(&tc.ast.types[t]) || tc.lit_float(x)
                    };
                    let flex = matches!(self.ast.types[common].kind, TypeKind::PrimFloat { .. })
                        && literal(&lv, lt, self)
                        && literal(&rv, rt, self);
                    self.retype_binary_ops(b, &mut lv, &mut rv, common, trial);
                    let mut v = Val {
                        ty: Some(common),
                        ..Default::default()
                    };
                    if is_int_t(&self.ast.types[common]) {
                        if !self.fold_bin_int(b, op, &lv, &rv, &mut v, (trial, false)) {
                            return Val::default();
                        }
                    } else if lv.ck == ConstKind::Flt && rv.ck == ConstKind::Flt && op != TType::Mod
                    {
                        let mut x = lv.fval;
                        let mut y = rv.fval;
                        let is_f32_c = is_f32(&self.ast.types[common]);
                        if is_f32_c {
                            x = (x as f32) as f64;
                            y = (y as f32) as f64;
                        }
                        v.ck = ConstKind::Flt;
                        v.fval = match op {
                            TType::Plus => x + y,
                            TType::Minus => x - y,
                            TType::Mul => x * y,
                            _ => {
                                if y != 0.0 {
                                    x / y
                                } else {
                                    0.0
                                }
                            }
                        };
                        if is_f32_c {
                            v.fval = (v.fval as f32) as f64;
                        }
                    }
                    v.litfloat = flex && v.ck != ConstKind::Flt;
                    if !trial {
                        self.ast.nodes[b].lit_float = v.litfloat;
                    }
                    if flex {
                        if lv.constfrom.is_some() && rv.constfrom.is_some() {
                            self.rely_on_named(&rv, b);
                        }
                        v.constfrom = if lv.constfrom.is_some() {
                            lv.constfrom
                        } else {
                            rv.constfrom
                        };
                    }
                    v
                }
                _ => unreachable!(),
            }
        })();

        self.unifytrial = prev_ut;
        self.litrecord = prev_lr;
        res
    }

    pub fn numeric_unary(&mut self, u: NodeId, cv: &Val, trial: bool) -> Val {
        let mut v = cv.clone();
        let NodeKind::Unary { op, expr: child } = self.ast.nodes[u].kind else {
            unreachable!()
        };
        if v.notconst && op == TType::Minus {
            v.flexint = false;
            v.notconst = false;
            v.ck = ConstKind::Int;
            v.ival = !v.litlo;
        }
        let t = self.load_type(v.ty.unwrap());
        let mut r = Val::default();
        match op {
            TType::Minus => {
                if is_int_t(&self.ast.types[t]) {
                    if v.ck == ConstKind::Int && (v.uns || v.ival != i64::MIN) {
                        if v.uns && v.ival != i64::MIN {
                            if !trial {
                                self.error(u, "negated constant too large for i64");
                            }
                            return Val::default();
                        }
                        r.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
                        r.ck = ConstKind::Int;
                        r.ival = if v.uns { i64::MIN } else { -v.ival };
                        r.constfrom = v.constfrom;
                        if !trial {
                            self.ast.nodes[child].expr_type = r.ty;
                        }
                        return r;
                    }
                    let TypeKind::PrimInt(s) = self.ast.types[t].kind else {
                        unreachable!()
                    };
                    if is_unsigned(s) {
                        let ts = self.type_str(t);
                        if !trial {
                            self.error(u, format!("cannot negate a value of unsigned type {ts} (convert with `as`)"));
                        }
                        return Val::default();
                    }
                    r.ty = Some(t);
                } else if matches!(self.ast.types[t].kind, TypeKind::PrimFloat { .. }) {
                    r.ty = Some(t);
                    if v.ck == ConstKind::Flt {
                        r.ck = ConstKind::Flt;
                        r.fval = -v.fval;
                    } else {
                        r.litfloat = self.lit_float(&v);
                    }
                    r.constfrom = v.constfrom;
                    if !trial {
                        self.ast.nodes[u].lit_float = r.litfloat;
                    }
                } else if self.elementwise_ok(t) {
                    if let Some(leaf) = self.unsigned_leaf(t) {
                        let (ts, ls) = (self.type_str(t), self.type_str(leaf));
                        if !trial {
                            self.error(u, format!("cannot negate a value of type {ts}, which holds the unsigned type {ls}"));
                        }
                        return Val::default();
                    }
                    r.ty = Some(t);
                } else {
                    let ts = self.type_str(t);
                    if !trial {
                        self.error(u, format!("cannot negate a value of type {ts}"));
                    }
                    return Val::default();
                }
                r
            }
            TType::BitNot => {
                if !is_int_t(&self.ast.types[t]) {
                    let ts = self.type_str(t);
                    if !trial {
                        self.error(u, format!("~ requires an integer, got {ts}"));
                    }
                    return Val::default();
                }
                if v.ck == ConstKind::Int && !v.uns && v.ival >= 0 {
                    r.ty = Some(self.ast.int_types[IntStorage::I64 as usize]);
                    r.flexint = true;
                    r.notconst = true;
                    r.litlo = v.ival;
                    r.lithi = v.ival;
                    r.constfrom = v.constfrom;
                    if !trial {
                        self.ast.nodes[child].expr_type = r.ty;
                        self.ast.nodes[u].flex_int = true;
                    }
                    return r;
                }
                if v.ck == ConstKind::Int {
                    r.ty = Some(
                        self.ast.int_types[if v.uns {
                            IntStorage::U64 as usize
                        } else {
                            IntStorage::I64 as usize
                        }],
                    );
                    r.ck = ConstKind::Int;
                    r.ival = !v.ival;
                    r.uns = v.uns && r.ival < 0;
                    r.constfrom = v.constfrom;
                    if !trial {
                        self.ast.nodes[child].expr_type = r.ty;
                    }
                    return r;
                }
                r.ty = Some(t);
                if v.flexint {
                    r.flexint = true;
                    r.litlo = v.litlo;
                    r.lithi = v.lithi;
                }
                if !trial {
                    self.ast.nodes[u].flex_int = r.flexint;
                }
                r
            }
            _ => unreachable!(),
        }
    }

    pub fn int_to_float(&self, v: &mut Val, ft: TypeId) {
        let is_f32 = is_f32(&self.ast.types[ft]);
        if v.ck == ConstKind::Int {
            v.ck = ConstKind::Flt;
            let mut f = if v.uns {
                (v.ival as u64) as f64
            } else {
                v.ival as f64
            };
            if is_f32 {
                f = if v.uns {
                    ((v.ival as u64) as f32) as f64
                } else {
                    (v.ival as f32) as f64
                };
            }
            v.fval = f;
            v.uns = false;
        }
        v.r#unsized = false;
        v.unsized_param = None;
        v.litint = false;
        v.flexint = false;
        v.nonneg = false;
        v.lvalue = false;
        v.ty = Some(ft);
    }

    pub fn to_float(&mut self, n: &mut NodeId, from: TypeId, ft: TypeId) {
        let nid = *n;
        if self.ast.nodes[nid].implicit
            && let NodeKind::AsCast { ref mut ty, .. } = self.ast.nodes[nid].kind
        {
            *ty = ft;
            self.ast.nodes[nid].to_type = Some(ft);
            self.ast.nodes[nid].expr_type = Some(ft);
        } else {
            self.ast.nodes[nid].expr_type = Some(from);
            let line = self.ast.nodes[nid].line;
            let new_n = self.ast.new_node(
                NodeKind::AsCast {
                    expr: nid,
                    ty: ft,
                    unchecked: false,
                },
                line,
            );
            self.ast.nodes[new_n].implicit = true;
            self.ast.nodes[new_n].to_type = Some(ft);
            self.ast.nodes[new_n].expr_type = Some(ft);
            *n = new_n;
        }
    }

    pub fn retype_flex(&mut self, n: &mut NodeId, t: TypeId) {
        self.ast.nodes[*n].expr_type = Some(t);
        let nid = *n;
        if self.ast.nodes[nid].lit_float {
            if let NodeKind::Binary { lhs, rhs, .. } = self.ast.nodes[nid].kind {
                let (mut l, mut r) = (lhs, rhs);
                self.retype_flex(&mut l, t);
                self.retype_flex(&mut r, t);
                if let NodeKind::Binary {
                    lhs: ref mut lo,
                    rhs: ref mut ro,
                    ..
                } = self.ast.nodes[nid].kind
                {
                    *lo = l;
                    *ro = r;
                }
                return;
            } else if let NodeKind::Unary { expr, .. } = self.ast.nodes[nid].kind {
                let mut c = expr;
                self.retype_flex(&mut c, t);
                if let NodeKind::Unary {
                    expr: ref mut co, ..
                } = self.ast.nodes[nid].kind
                {
                    *co = c;
                }
                return;
            }
        }
        if self.ast.nodes[nid].implicit
            && let NodeKind::AsCast { ref mut ty, .. } = self.ast.nodes[nid].kind
        {
            *ty = t;
            self.ast.nodes[nid].to_type = Some(t);
        } else {
            self.retype_branches(nid, t);
        }
    }

    pub fn retype_flex_int(&mut self, n: NodeId, t: TypeId) {
        self.ast.nodes[n].expr_type = Some(t);
        if self.ast.nodes[n].flex_int {
            if let NodeKind::Binary { op, lhs, rhs } = self.ast.nodes[n].kind {
                self.retype_flex_int(lhs, t);
                if op != TType::Shl && op != TType::Shr {
                    self.retype_flex_int(rhs, t);
                }
                return;
            } else if let NodeKind::Unary { expr, .. } = self.ast.nodes[n].kind {
                self.retype_flex_int(expr, t);
                return;
            }
        }
        self.retype_branches(n, t);
    }
}
