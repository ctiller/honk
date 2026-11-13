use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> Optimizer<'a> {
    pub fn opt_node(&mut self, n: NodeId) -> NodeId {
        let kind = self.ast.nodes[n].kind.clone();
        match kind {
            NodeKind::IntLit { .. }
            | NodeKind::FltLit { .. }
            | NodeKind::BoolLit(_)
            | NodeKind::StrLit { .. }
            | NodeKind::NullLit
            | NodeKind::SelfRef
            | NodeKind::Continue
            | NodeKind::FnDecl(_) => n,

            NodeKind::Defer(body) => {
                self.opt_block(body);
                if let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[body].kind
                    && stmts.is_empty()
                    && tail.is_none()
                {
                    return body;
                }
                n
            }

            NodeKind::Ident { .. } => {
                if let Some(vdef) = self.ast.nodes[n].vdef
                    && let Some(&lit) = self.consts.get(&vdef)
                {
                    self.propagated += 1;
                    let expr_type = self.ast.nodes[n].expr_type;
                    return self.clone_lit(lit, expr_type);
                }
                n
            }

            NodeKind::Unary { op, expr } => {
                let new_expr = if op == TType::BitAnd {
                    self.opt_viewed(expr, false)
                } else {
                    self.opt(expr)
                };
                if let NodeKind::Unary { expr: child, .. } = &mut self.ast.nodes[n].kind {
                    *child = new_expr;
                }
                match op {
                    TType::Minus => {
                        if let NodeKind::IntLit { val, is_uns, .. } = self.ast.nodes[new_expr].kind
                        {
                            if let Some(t) = Self::int_type_of(self.ast, new_expr) {
                                let TypeKind::PrimInt(s) = self.ast.types[t].kind else {
                                    return n;
                                };
                                if is_uns {
                                    return if val == i64::MIN {
                                        self.new_int(n, i64::MIN)
                                    } else {
                                        n
                                    };
                                }
                                if val != i64::MIN && fits_int_storage(-val, false, s) {
                                    return self.new_int(n, -val);
                                }
                            }
                        } else if let NodeKind::FltLit { val, ref attr } =
                            self.ast.nodes[new_expr].kind
                        {
                            let at_f32 = [n, new_expr].iter().any(|&m| {
                                self.ast.nodes[m]
                                    .expr_type
                                    .is_some_and(|t| is_f32(&self.ast.types[t]))
                            });
                            let v = if at_f32 { flt_at_f32(val, attr) } else { val };
                            return self.new_flt(n, -v);
                        }
                    }
                    TType::BitNot => {
                        if let NodeKind::IntLit { val, .. } = self.ast.nodes[new_expr].kind
                            && let Some(t) = Self::int_type_of(self.ast, new_expr)
                        {
                            let TypeKind::PrimInt(s) = self.ast.types[t].kind else {
                                return n;
                            };
                            return self.new_int(n, wrap_storage(!val, s));
                        }
                    }
                    TType::Not => {
                        if let NodeKind::BoolLit(b) = self.ast.nodes[new_expr].kind {
                            return self.new_bool(n, !b);
                        }
                    }
                    _ => {}
                }
                n
            }

            NodeKind::Binary { op, lhs, rhs } => {
                if op == TType::AndAnd || op == TType::OrOr {
                    let left = self.opt(lhs);
                    if let NodeKind::BoolLit(lb) = self.ast.nodes[left].kind {
                        self.folded += 1;
                        return if op == TType::AndAnd {
                            if lb { self.opt(rhs) } else { left }
                        } else {
                            if lb { left } else { self.opt(rhs) }
                        };
                    }
                    self.branch_depth += 1;
                    let right = self.opt_in(n, rhs);
                    self.branch_depth -= 1;
                    if let NodeKind::BoolLit(rb) = self.ast.nodes[right].kind
                        && ((op == TType::AndAnd && rb) || (op == TType::OrOr && !rb))
                    {
                        self.folded += 1;
                        return left;
                    }
                    if let NodeKind::Binary { lhs: l, rhs: r, .. } = &mut self.ast.nodes[n].kind {
                        *l = left;
                        *r = right;
                    }
                    return n;
                }
                let left = self.opt(lhs);
                let right = self.opt(rhs);
                if let NodeKind::Binary { lhs: l, rhs: r, .. } = &mut self.ast.nodes[n].kind {
                    *l = left;
                    *r = right;
                }

                let compare = |opt: &mut Optimizer,
                               op: TType,
                               lt: bool,
                               gt: bool,
                               eq: bool|
                 -> Option<NodeId> {
                    match op {
                        TType::Lt => Some(opt.new_bool(n, lt)),
                        TType::Gt => Some(opt.new_bool(n, gt)),
                        TType::LtEq => Some(opt.new_bool(n, lt || eq)),
                        TType::GtEq => Some(opt.new_bool(n, gt || eq)),
                        TType::Eq => Some(opt.new_bool(n, eq)),
                        TType::Neq => Some(opt.new_bool(n, !eq)),
                        _ => None,
                    }
                };

                if let (NodeKind::IntLit { val: li, .. }, NodeKind::IntLit { val: ri, .. }) =
                    (&self.ast.nodes[left].kind, &self.ast.nodes[right].kind)
                {
                    let (li, ri) = (*li, *ri);
                    let Some(ot) = Self::int_type_of(self.ast, left) else {
                        return n;
                    };
                    let TypeKind::PrimInt(s) = self.ast.types[ot].kind else {
                        return n;
                    };
                    let mut r = 0;
                    if fold_int_op(op, li, ri, s, &mut r) {
                        return self.new_int(n, r);
                    }
                    let c = if is_unsigned(s) {
                        let (a, b) = (li as u64, ri as u64);
                        compare(self, op, a < b, a > b, a == b)
                    } else {
                        compare(self, op, li < ri, li > ri, li == ri)
                    };
                    return c.unwrap_or(n);
                }

                if let (
                    NodeKind::FltLit { val: lf, attr: la },
                    NodeKind::FltLit { val: rf, attr: ra },
                ) = (&self.ast.nodes[left].kind, &self.ast.nodes[right].kind)
                {
                    let (lf32, rf32) = (flt_at_f32(*lf, la), flt_at_f32(*rf, ra));
                    let (lf, rf) = (*lf, *rf);
                    // Literals adapted to f32 are rounded there, once (§6.3).
                    let at_f32 = |m: NodeId| {
                        self.ast.nodes[m]
                            .expr_type
                            .is_some_and(|t| is_f32(&self.ast.types[t]))
                    };
                    let f32_op = (at_f32(left) && at_f32(right)) || at_f32(n);
                    let (a, b) = if f32_op { (lf32, rf32) } else { (lf, rf) };
                    match op {
                        TType::Plus => {
                            return self.new_flt(
                                n,
                                if f32_op {
                                    ((a + b) as f32) as f64
                                } else {
                                    a + b
                                },
                            );
                        }
                        TType::Minus => {
                            return self.new_flt(
                                n,
                                if f32_op {
                                    ((a - b) as f32) as f64
                                } else {
                                    a - b
                                },
                            );
                        }
                        TType::Mul => {
                            return self.new_flt(
                                n,
                                if f32_op {
                                    ((a * b) as f32) as f64
                                } else {
                                    a * b
                                },
                            );
                        }
                        TType::Div => {
                            return self.new_flt(
                                n,
                                if f32_op {
                                    ((a / b) as f32) as f64
                                } else {
                                    a / b
                                },
                            );
                        }
                        _ => {}
                    }
                    if let Some(c) = compare(self, op, a < b, a > b, a == b) {
                        return c;
                    }
                    return n;
                }

                if let (NodeKind::BoolLit(lb), NodeKind::BoolLit(rb)) =
                    (&self.ast.nodes[left].kind, &self.ast.nodes[right].kind)
                    && (op == TType::Eq || op == TType::Neq)
                {
                    return self.new_bool(n, (*lb == *rb) == (op == TType::Eq));
                }
                n
            }

            NodeKind::Dot { obj, .. } => {
                let is_field = self.ast.nodes[n].is_field();
                let new_obj = if is_field && self.viewed(n) {
                    self.opt_viewed(obj, false)
                } else {
                    self.opt(obj)
                };
                if let NodeKind::Dot { obj: o, .. } = &mut self.ast.nodes[n].kind {
                    *o = new_obj;
                }
                let member = self.ast.nodes[n].member;
                if (member == BuiltinKind::Len as i32 || member == BuiltinKind::Cap as i32)
                    && matches!(self.ast.nodes[new_obj].kind, NodeKind::Ident { .. })
                {
                    let mut t = self.ast.nodes[new_obj].expr_type;
                    if let Some(tid) = t
                        && let TypeKind::Ref {
                            sub,
                            optional: false,
                            ..
                        } = self.ast.types[tid].kind
                    {
                        t = Some(sub);
                    }
                    if let Some(tid) = t
                        && let TypeKind::Array {
                            akind,
                            size,
                            size_expr,
                            ..
                        } = &self.ast.types[tid].kind
                    {
                        if member == BuiltinKind::Len as i32
                            && *akind == ArrayKind::Fixed
                            && *size >= 0
                        {
                            return self.new_int(n, *size);
                        }
                        if member == BuiltinKind::Cap as i32
                            && *akind == ArrayKind::Limited
                            && size_expr.is_some()
                            && *size >= 0
                        {
                            return self.new_int(n, *size);
                        }
                    }
                }
                n
            }

            NodeKind::Call { .. } => {
                if let Some(r) = self.try_reassoc(n) {
                    return r;
                }
                let builtin = self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .map(|ci| ci.builtin)
                    .unwrap_or(-1);
                let recv = builtin >= 0
                    && (crate::builtins::builtin_by_kind(builtin).flags
                        & crate::builtins::BF_MEMBER)
                        != 0;
                let callee = match &self.ast.nodes[n].kind {
                    NodeKind::Call { callee, .. } => *callee,
                    _ => unreachable!(),
                };
                let is_dot = matches!(self.ast.nodes[callee].kind, NodeKind::Dot { .. });
                if is_dot {
                    let d_obj = match &self.ast.nodes[callee].kind {
                        NodeKind::Dot { obj, .. } => *obj,
                        _ => unreachable!(),
                    };
                    let new_obj = if Self::hooked(self.ast, n, 0) {
                        self.opt_rendered(d_obj)
                    } else if recv {
                        self.opt_viewed(d_obj, false)
                    } else {
                        self.opt(d_obj)
                    };
                    if let NodeKind::Dot { obj: o, .. } = &mut self.ast.nodes[callee].kind {
                        *o = new_obj;
                    }
                }
                let args = match &self.ast.nodes[n].kind {
                    NodeKind::Call { args, .. } => args.clone(),
                    _ => unreachable!(),
                };
                let mut new_args = Vec::with_capacity(args.len());
                for (i, &arg) in args.iter().enumerate() {
                    let k = i + if is_dot { 1 } else { 0 };
                    let new_arg = if Self::hooked(self.ast, n, k) {
                        self.opt_rendered(arg)
                    } else if recv && !is_dot && i == 0 {
                        self.opt_viewed(arg, false)
                    } else {
                        self.opt_in(n, arg)
                    };
                    new_args.push(new_arg);
                }
                if let NodeKind::Call {
                    args: call_args, ..
                } = &mut self.ast.nodes[n].kind
                {
                    *call_args = new_args;
                }
                let (fv_body, default_init) = self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .map(|ci| (ci.fv_body, ci.default_init))
                    .unwrap_or((None, None));
                if let Some(fvb) = fv_body {
                    self.opt_block(fvb);
                }
                if let Some(di) = default_init {
                    let new_di = self.opt(di);
                    if let Some(ci) = self.ast.nodes[n].call_info.as_mut() {
                        ci.default_init = Some(new_di);
                    }
                }
                if builtin == BuiltinKind::Assert as i32
                    && let Some(fa) = self.ast.first_arg(n)
                    && let NodeKind::BoolLit(true) = self.ast.nodes[fa].kind
                {
                    self.folded += 1;
                    return self.empty_block(n);
                }
                if let Some(r) = self.try_inline(n) {
                    return r;
                }
                if let Some(r) = self.try_base_case(n) {
                    return r;
                }
                n
            }

            NodeKind::Index { obj, idx } => {
                let new_obj = if self.viewed(n) || !Self::code_free(self.ast, idx) {
                    self.opt_viewed(obj, false)
                } else {
                    self.opt(obj)
                };
                let new_idx = self.opt(idx);
                if let NodeKind::Index { obj: o, idx: i } = &mut self.ast.nodes[n].kind {
                    *o = new_obj;
                    *i = new_idx;
                }
                n
            }

            NodeKind::SliceExpr { obj, lo, hi, .. } => {
                let new_obj = self.opt_viewed(obj, false);
                let new_lo = lo.map(|x| self.opt(x));
                let new_hi = hi.map(|x| self.opt(x));
                if let NodeKind::SliceExpr {
                    obj: o,
                    lo: l,
                    hi: h,
                    ..
                } = &mut self.ast.nodes[n].kind
                {
                    *o = new_obj;
                    *l = new_lo;
                    *h = new_hi;
                }
                n
            }

            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => {
                let child = self.opt(expr);
                if let NodeKind::AsCast { expr: ch, .. } = &mut self.ast.nodes[n].kind {
                    *ch = child;
                }
                let tt = self.ast.nodes[n].to_type.unwrap_or(ty);
                if self.ast.types[tt].ix.is_some() {
                    return n;
                }
                if let NodeKind::IntLit { val, is_uns, .. } = self.ast.nodes[child].kind {
                    let st = Self::int_type_of(self.ast, child);
                    let s_is_u64 = st.is_some_and(|t| {
                        matches!(self.ast.types[t].kind, TypeKind::PrimInt(IntStorage::U64))
                    });
                    let suns = val < 0 && (is_uns || s_is_u64);
                    match self.ast.types[tt].kind {
                        TypeKind::PrimInt(storage) => {
                            if unchecked {
                                return self.new_int(n, wrap_storage(val, storage));
                            }
                            if fits_int_storage(val, suns, storage) {
                                return self.new_int(n, val);
                            }
                        }
                        TypeKind::PrimFloat { is_f32: f32_ty } if !suns => {
                            let v = if f32_ty {
                                (val as f32) as f64
                            } else {
                                val as f64
                            };
                            return self.new_flt(n, v);
                        }
                        _ => {}
                    }
                    return n;
                }
                if let NodeKind::FltLit { val, ref attr } = self.ast.nodes[child].kind {
                    let is_f32_lit = self.ast.nodes[child]
                        .expr_type
                        .is_some_and(|t| is_f32(&self.ast.types[t]));
                    let d = if is_f32_lit {
                        flt_at_f32(val, attr)
                    } else {
                        val
                    };
                    match self.ast.types[tt].kind {
                        TypeKind::PrimInt(storage) => {
                            if (-9223372036854775808.0..9223372036854775808.0).contains(&d) {
                                let t = d as i64;
                                if unchecked {
                                    return self.new_int(n, wrap_storage(t, storage));
                                }
                                if (t as f64) == d && fits_int_storage(t, false, storage) {
                                    return self.new_int(n, t);
                                }
                            }
                        }
                        TypeKind::PrimFloat { is_f32: f32_ty } => {
                            let v = if f32_ty { (d as f32) as f64 } else { d };
                            return self.new_flt(n, v);
                        }
                        _ => {}
                    }
                }
                n
            }

            NodeKind::RangeExpr { lo, hi } => {
                let (new_lo, new_hi) = (self.opt(lo), self.opt(hi));
                if let NodeKind::RangeExpr { lo: l, hi: h } = &mut self.ast.nodes[n].kind {
                    *l = new_lo;
                    *h = new_hi;
                }
                n
            }

            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => {
                let new_elems = elems.iter().map(|&e| self.opt(e)).collect();
                let new_fill_val = fill_val.map(|fv| self.opt_in(n, fv));
                let new_fill_count = fill_count.map(|fc| self.opt(fc));
                let new_cap_expr = cap_expr.map(|ce| self.opt(ce));
                if let NodeKind::ArrayLit {
                    elems: e,
                    fill_val: fv,
                    fill_count: fc,
                    cap_expr: ce,
                } = &mut self.ast.nodes[n].kind
                {
                    *e = new_elems;
                    *fv = new_fill_val;
                    *fc = new_fill_count;
                    *ce = new_cap_expr;
                }
                n
            }

            NodeKind::StructLit { inits, .. } => {
                let new_inits = inits
                    .into_iter()
                    .map(|mut fi| {
                        fi.val = self.opt(fi.val);
                        fi
                    })
                    .collect();
                if let NodeKind::StructLit { inits: s_inits, .. } = &mut self.ast.nodes[n].kind {
                    *s_inits = new_inits;
                }
                n
            }

            NodeKind::Block { .. } => {
                self.opt_block(n);
                if let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[n].kind
                    && stmts.is_empty()
                    && let Some(t) = *tail
                {
                    return t;
                }
                n
            }

            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                let new_cond = self.opt(cond);
                if let NodeKind::IfExpr { cond: c, .. } = &mut self.ast.nodes[n].kind {
                    *c = new_cond;
                }
                if let NodeKind::BoolLit(b) = self.ast.nodes[new_cond].kind {
                    let taken = if b { Some(then_b) } else { else_b };
                    let Some(taken) = taken else {
                        self.folded += 1;
                        return self.empty_block(n);
                    };
                    let expr_type = self.ast.nodes[n].expr_type;
                    let is_void =
                        expr_type.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Void));
                    let taken_type = self.ast.nodes[taken].expr_type;
                    if is_void || Self::same_type(self.ast, taken_type, expr_type) {
                        self.folded += 1;
                        return self.opt(taken);
                    }
                }
                let then_leaves = Self::leaves(self.ast, then_b);
                let else_leaves = else_b.is_some_and(|eb| Self::leaves(self.ast, eb));
                let flat = self.ast.nodes[n].flat;
                let then_cold = then_leaves && !else_leaves && !flat;
                let else_cold = else_leaves && (flat || !then_leaves);
                let k = Self::around(self.ast, n, then_b);
                self.branch_depth += 1;
                self.depth += k;
                self.cold_depth += then_cold as i32;
                self.opt_block(then_b);
                self.cold_depth -= then_cold as i32;
                self.depth -= k;
                self.cold_depth += else_cold as i32;
                let new_else_b = else_b.map(|eb| self.opt_in(n, eb));
                self.cold_depth -= else_cold as i32;
                self.branch_depth -= 1;
                if let NodeKind::IfExpr { else_b: eb, .. } = &mut self.ast.nodes[n].kind {
                    *eb = new_else_b;
                }
                n
            }

            NodeKind::MatchExpr { scrutinee, arms } => {
                let new_scrutinee = self.opt(scrutinee);
                if let NodeKind::MatchExpr { scrutinee: s, .. } = &mut self.ast.nodes[n].kind {
                    *s = new_scrutinee;
                }
                if let NodeKind::IntLit { val: iv, .. } = self.ast.nodes[new_scrutinee].kind {
                    let st = Self::int_type_of(self.ast, new_scrutinee);
                    let uns = st.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::PrimInt(s) if is_unsigned(s)));
                    let in_range = |arm: &MatchArm| -> bool {
                        for r in &arm.ranges {
                            let hit = if uns {
                                (iv as u64) >= (r.lo as u64) && (iv as u64) <= (r.hi as u64)
                            } else {
                                iv >= r.lo && iv <= r.hi
                            };
                            if hit {
                                return true;
                            }
                        }
                        false
                    };
                    let sel = arms.iter().find(|arm| {
                        arm.pat.as_ref().is_some_and(|p| p.is_wildcard) || in_range(arm)
                    });
                    if let Some(sel) = sel
                        && let Some(body) = sel.body
                    {
                        let expr_type = self.ast.nodes[n].expr_type;
                        let is_void = expr_type
                            .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Void));
                        let body_type = self.ast.nodes[body].expr_type;
                        if is_void || Self::same_type(self.ast, body_type, expr_type) {
                            self.folded += 1;
                            return self.opt(body);
                        }
                    }
                }
                self.branch_depth += 1;
                let mut new_arms = Vec::with_capacity(arms.len());
                for mut arm in arms {
                    arm.body = arm.body.map(|b| self.opt_in(n, b));
                    new_arms.push(arm);
                }
                self.branch_depth -= 1;
                if let NodeKind::MatchExpr { arms: a, .. } = &mut self.ast.nodes[n].kind {
                    *a = new_arms;
                }
                n
            }

            NodeKind::EarlyBlock(body) => {
                self.opt_block(body);
                n
            }

            NodeKind::While { cond, body } => {
                self.loop_depth += 1;
                self.loop_nodes.push(n);
                let new_cond = self.opt_in(n, cond);
                if let NodeKind::While { cond: c, .. } = &mut self.ast.nodes[n].kind {
                    *c = new_cond;
                }
                if let NodeKind::BoolLit(false) = self.ast.nodes[new_cond].kind {
                    self.loop_nodes.pop();
                    self.loop_depth -= 1;
                    self.folded += 1;
                    return self.empty_block(n);
                }
                self.opt_block(body);
                self.loop_nodes.pop();
                self.loop_depth -= 1;
                n
            }

            NodeKind::LoopExpr { body } => {
                self.loop_depth += 1;
                self.loop_nodes.push(n);
                self.opt_block(body);
                self.loop_nodes.pop();
                self.loop_depth -= 1;
                n
            }

            NodeKind::ForLoop { iter, body, .. } => {
                let new_iter = self.opt_viewed(iter, false);
                if let NodeKind::ForLoop { iter: it, .. } = &mut self.ast.nodes[n].kind {
                    *it = new_iter;
                }
                self.loop_depth += 1;
                self.loop_nodes.push(n);
                self.opt_block(body);
                self.loop_nodes.pop();
                self.loop_depth -= 1;
                n
            }

            NodeKind::Return { vals, .. } => {
                let new_vals = vals.into_iter().map(|v| self.opt(v)).collect();
                if let NodeKind::Return { vals: vs, .. } = &mut self.ast.nodes[n].kind {
                    *vs = new_vals;
                }
                n
            }

            NodeKind::Break(val) => {
                let new_val = val.map(|x| self.opt(x));
                if let NodeKind::Break(v) = &mut self.ast.nodes[n].kind {
                    *v = new_val;
                }
                n
            }

            NodeKind::Assign { lhs, rhs, .. } => {
                let (new_lhs, new_rhs) = (self.opt(lhs), self.opt(rhs));
                if let NodeKind::Assign { lhs: l, rhs: r, .. } = &mut self.ast.nodes[n].kind {
                    *l = new_lhs;
                    *r = new_rhs;
                }
                n
            }

            NodeKind::IncDec { lhs, .. } => {
                let new_lhs = self.opt(lhs);
                if let NodeKind::IncDec { lhs: l, .. } = &mut self.ast.nodes[n].kind {
                    *l = new_lhs;
                }
                n
            }

            NodeKind::InlineBlock { body, .. } => {
                self.opt_block(body);
                n
            }

            _ => panic!("unexpected node kind in opt_node"),
        }
    }
}
