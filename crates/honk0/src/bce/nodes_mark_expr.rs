use std::collections::BTreeSet;

use crate::ast::*;
use crate::bce::state::*;
use crate::builtins::BuiltinKind;
use crate::clone::walk::children;
use crate::token::{IntStorage, TType};

pub(crate) fn zterm(off: i64) -> Term {
    Term {
        ok: true,
        b: Base::default(),
        off,
    }
}

pub(crate) fn zterm_b(b: Base) -> Term {
    Term {
        ok: true,
        b,
        off: 0,
    }
}

pub(crate) fn adm_term(bce: &mut Bce<'_>, n: NodeId) -> Term {
    let t = bce.term_of(Some(n));
    if bce.cmp_admissible(&t) {
        t
    } else {
        Term::default()
    }
}

pub(crate) fn is_machine_int(ast: &Ast, t: Option<TypeId>) -> bool {
    let Some(tid) = t else { return false };
    match ast.types[tid].kind {
        TypeKind::PrimInt(s) => s != IntStorage::U64 && s != IntStorage::Varint,
        _ => false,
    }
}

pub(crate) fn is_arr(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Array { .. }))
}

pub(crate) fn is_slice(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Slice { .. }))
}

pub(crate) fn ref_sub(ast: &Ast, ty: Option<TypeId>) -> Option<TypeId> {
    ty.and_then(|t| match &ast.types[t].kind {
        TypeKind::Ref { sub, .. } => Some(*sub),
        _ => None,
    })
}

fn slice_len_term(lot: Term, hit: Term) -> Term {
    if !lot.ok || !hit.ok {
        Term::default()
    } else if lot.b == hit.b {
        zterm(Bce::sat_sub(hit.off, lot.off))
    } else if lot.b.kind == BaseKind::Zero && lot.off == 0 {
        hit
    } else {
        Term::default()
    }
}

impl<'a> Bce<'a> {
    pub fn arg_nodes(&self, call: NodeId) -> Vec<NodeId> {
        let mut an = Vec::new();
        if let NodeKind::Call { callee, args, .. } = &self.ast.nodes[call].kind {
            if let NodeKind::Dot { obj, .. } = self.ast.nodes[*callee].kind {
                an.push(obj);
            }
            an.extend_from_slice(args);
        }
        an
    }

    pub fn bce_mark(&mut self, n: NodeId) {
        let is_ident = matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. });
        if let NodeKind::InlineBlock { spec, body, .. } = self.ast.nodes[n].kind {
            let roots: Vec<_> = self.ast.fnspecs[spec]
                .class_roots
                .iter()
                .copied()
                .filter(|&r| r != usize::MAX)
                .collect();
            let mut locals = BTreeSet::new();
            self.inline_decls(body, &mut locals);
            self.inl_locals.push((roots, locals));
        }
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => {
                if let Some(v) = self.ast.nodes[n].vdef {
                    self.note_var(v);
                }
            }
            NodeKind::Unary { op, expr } => {
                let op = *op;
                let expr = *expr;
                if op == TType::BitAnd {
                    self.mark_addr(expr);
                }
            }
            NodeKind::Dot { obj, .. } => {
                let obj = *obj;
                if self.ast.nodes[n].member == BuiltinKind::Len as i32 {
                    self.note_place(obj);
                }
            }
            NodeKind::Index { obj, idx } => {
                let obj = *obj;
                let idx = *idx;
                self.note_place(obj);
                self.note_rel(obj, Some(idx));
            }
            NodeKind::SliceExpr { obj, lo, hi, .. } => {
                let obj = *obj;
                let lo = *lo;
                let hi = *hi;
                self.note_place(obj);
                if let Some(lo) = lo {
                    self.note_rel(obj, Some(lo));
                }
                if let Some(hi) = hi {
                    self.note_rel(obj, Some(hi));
                }
            }
            NodeKind::Call { .. } => {
                let fv_params = self.ast.nodes[n]
                    .call_info
                    .as_ref()
                    .map(|ci| ci.fv_params.clone())
                    .unwrap_or_default();
                for p in fv_params {
                    self.own_vars.insert(p);
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let scrutinee = *scrutinee;
                let arms = arms.clone();
                for arm in &arms {
                    if let Some(pat) = &arm.pat
                        && pat.by_ref
                    {
                        self.mark_addr(scrutinee);
                    }
                    if let Some(binder) = arm.binder {
                        self.note_var(binder);
                        self.own_vars.insert(binder);
                    }
                }
            }
            NodeKind::ForLoop { iter, .. } => {
                let iter = *iter;
                let iter_kind = self.ast.nodes[n].iter_kind;
                let vdef = self.ast.nodes[n].vdef;
                let idx_def = self.ast.nodes[n].idx_def;
                if (iter_kind == 2 || iter_kind == 3)
                    && vdef.is_some_and(|v| !self.ast.vardefs[v].copy_bind)
                {
                    self.mark_addr(iter);
                }
                if let Some(v) = vdef {
                    self.note_var(v);
                    self.own_vars.insert(v);
                }
                if let Some(i) = idx_def {
                    self.note_var(i);
                    self.own_vars.insert(i);
                }
            }
            NodeKind::VarDecl { inits, .. } => {
                let defs = self.ast.nodes[n].defs.clone();
                let inits_len = inits.len();
                for &d in &defs {
                    self.note_var(d);
                    self.own_vars.insert(d);
                }
                if defs.len() == 1 && inits_len == 1 {
                    self.wdecl.insert(defs[0]);
                    self.alias_inlined_ref(n, defs[0]);
                } else {
                    for &d in &defs {
                        self.wbad.insert(d);
                    }
                }
            }
            NodeKind::Assign { op, lhs, rhs } => {
                let op = *op;
                let lhs = *lhs;
                let rhs = *rhs;
                let is_ident = matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. });
                let vdef = self.ast.nodes[lhs].vdef;
                let pointee = self.ast.nodes[n].pointee;
                if is_ident
                    && !pointee
                    && let Some(v) = vdef
                {
                    let lit = match self.ast.nodes[rhs].kind {
                        NodeKind::IntLit { val, is_uns, .. } => Some((val, is_uns)),
                        _ => None,
                    };
                    if op == TType::Assign {
                        self.wkinds.entry(v).or_default().setw = true;
                    } else if (op == TType::PlusEq || op == TType::MinusEq)
                        && lit.is_some_and(|(val, uns)| !uns && Self::small_off(val))
                    {
                        let val = lit.unwrap().0;
                        let c = if op == TType::PlusEq { val } else { -val };
                        if c >= 0 {
                            self.wkinds.entry(v).or_default().inc = true;
                        } else {
                            self.wkinds.entry(v).or_default().dec = true;
                        }
                    } else if self.is_unit_step(n, v) {
                        self.wkinds.entry(v).or_default().inc = true;
                    } else if (op == TType::PlusEq || op == TType::MinusEq)
                        && !self.writes_var(rhs, v)
                    {
                        self.wkinds.entry(v).or_default().setw = true;
                    } else {
                        self.wbad.insert(v);
                    }
                }
            }
            NodeKind::IncDec { op, lhs } => {
                let op = *op;
                let lhs = *lhs;
                if let NodeKind::Ident { .. } = self.ast.nodes[lhs].kind
                    && let Some(v) = self.ast.nodes[lhs].vdef
                {
                    let ty = self.ast.vardefs[v].ty;
                    let is_ref =
                        ty.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
                    if !is_ref {
                        if op == TType::Inc {
                            self.wkinds.entry(v).or_default().inc = true;
                        } else {
                            self.wkinds.entry(v).or_default().dec = true;
                        }
                    }
                }
            }
            _ => {}
        }
        if !is_ident {
            let mut chs = Vec::new();
            crate::clone::walk::run_children(self.ast, n, |ch| chs.push(ch));
            for ch in chs {
                self.bce_mark(ch);
            }
        }
    }

    pub fn walk(&mut self, n: NodeId) -> bool {
        self.bce_walk(n)
    }

    pub fn bce_walk(&mut self, n: NodeId) -> bool {
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => true,
            NodeKind::Unary { op, expr } => {
                let (op, expr, start_gen) = (*op, *expr, self.next_gen);
                self.walk(expr);
                self.judge_unary(n, op, expr, start_gen);
                true
            }
            NodeKind::Binary { op, lhs, rhs } => {
                let op = *op;
                let lhs = *lhs;
                let rhs = *rhs;
                self.walk_binary(n, op, lhs, rhs)
            }
            NodeKind::AsCast { expr, ty, .. } => {
                let expr = *expr;
                let ty = *ty;
                self.walk_as_cast(n, expr, ty)
            }
            NodeKind::Dot { obj, .. } => {
                let obj = *obj;
                self.walk(obj);
                true
            }
            NodeKind::Index { obj, idx } => {
                let obj = *obj;
                let idx = *idx;
                self.walk_index(n, obj, idx)
            }
            NodeKind::SliceExpr { .. } => self.walk_slice_expr(n),
            NodeKind::Call { .. } => self.walk_call(n),
            NodeKind::FunVal { .. } => true,

            // Statement / control-flow overrides in nodes_stmt.rs
            NodeKind::Block { .. } => self.walk_block(n),
            NodeKind::InlineBlock { .. } => self.walk_inline_block(n),
            NodeKind::EarlyBlock(_) => self.walk_early_block(n),
            NodeKind::IfExpr { .. } => self.walk_if_expr(n),
            NodeKind::MatchExpr { .. } => self.walk_match_expr(n),
            NodeKind::While { .. } => self.walk_while(n),
            NodeKind::LoopExpr { .. } => self.walk_loop_expr(n),
            NodeKind::ForLoop { .. } => self.walk_for_loop(n),
            NodeKind::VarDecl { .. } => self.walk_var_decl(n),
            NodeKind::Assign { .. } => self.walk_assign(n),
            NodeKind::IncDec { .. } => self.walk_inc_dec(n),
            NodeKind::Return { vals, .. } => {
                for v in vals.clone() {
                    self.walk(v);
                }
                false
            }
            NodeKind::Break(v) => {
                if let Some(v) = *v {
                    self.walk(v);
                }
                false
            }
            NodeKind::Continue => false,
            NodeKind::Defer(body) => {
                let body = *body;
                if self.mode != Mode::Kills {
                    let saved = std::mem::take(&mut self.flow);
                    self.loop_depth += 1;
                    self.walk(body);
                    self.loop_depth -= 1;
                    self.flow = saved;
                }
                self.strip_kills(body);
                true
            }

            // Default Node::BceWalk
            _ => {
                let mut fell = true;
                let mut chs = Vec::new();
                children(self.ast, n, |ch| chs.push(ch));
                for ch in chs {
                    if fell {
                        fell = self.walk(ch);
                    }
                }
                true
            }
        }
    }

    fn walk_binary(&mut self, n: NodeId, op: TType, left: NodeId, right: NodeId) -> bool {
        if (op == TType::AndAnd || op == TType::OrOr) && self.mode != Mode::Kills {
            self.walk(left);
            let after = self.flow.clone();
            if self.mode == Mode::Judge && !self.probing {
                self.probe_right(n);
            }
            if !self.probing && !self.has_kill_effects(left) {
                self.cond_facts(left, op == TType::AndAnd);
            }
            self.walk(right);
            let cur_flow = std::mem::take(&mut self.flow);
            self.flow = self.meet(&after, &cur_flow, &[]);
            return true;
        }
        self.walk(left);
        let start_gen = self.next_gen;
        self.walk(right);
        if self.mode != Mode::Kills && self.next_gen != start_gen {
            self.effectful_terms.insert(n);
        }
        if op == TType::Div || op == TType::Mod || op == TType::Shr {
            self.judge_unsigned(n);
        }
        if (op == TType::Plus || op == TType::Minus || op == TType::Mul)
            && self.mode == Mode::Judge
            && !self.effectful_terms.contains(&n)
            && let Some(ot) = Self::op_type(self.ast, n)
            && let TypeKind::PrimInt(s) = self.ast.types[ot].kind
            && s != IntStorage::Varint
            && (crate::ast::types::is_unsigned(s) || self.arithmetic_fits(left, right, op, s))
        {
            self.ast.nodes[n].nobc = true;
        }
        true
    }

    fn walk_as_cast(&mut self, n: NodeId, expr: NodeId, ty: TypeId) -> bool {
        let start_gen = self.next_gen;
        self.walk(expr);
        let to_type = self.ast.nodes[n].to_type.unwrap_or(ty);
        if self.ast.types[to_type].ix.is_some() {
            self.judge_index_cast(n);
        } else {
            self.judge_int_cast(n, start_gen);
        }
        true
    }

    fn walk_index(&mut self, n: NodeId, obj: NodeId, idx: NodeId) -> bool {
        self.walk(obj);
        let mut lent = if self.mode == Mode::Kills {
            Term::default()
        } else {
            self.len_term_of(obj)
        };
        self.walk(idx);
        if lent.b.kind == BaseKind::Len && lent.b != self.len_base(lent.b.id) {
            lent = Term::default();
        }
        self.judge_index(n, lent);
        true
    }

    fn walk_slice_expr(&mut self, n: NodeId) -> bool {
        let (obj, lo, hi, lo_from_end, hi_from_end) = match self.ast.nodes[n].kind {
            NodeKind::SliceExpr {
                obj,
                lo,
                hi,
                lo_from_end,
                hi_from_end,
            } => (obj, lo, hi, lo_from_end, hi_from_end),
            _ => return true,
        };
        let kills = self.mode == Mode::Kills;
        self.walk(obj);
        let lent = if kills {
            Term::default()
        } else {
            self.len_term_of(obj)
        };
        self.derived.remove(&n);
        if let Some(lo_node) = lo {
            self.walk(lo_node);
        }
        let mut lot = if kills {
            Term::default()
        } else {
            self.slice_bound(
                lo,
                lo_from_end,
                lent,
                Term {
                    ok: true,
                    b: Base::default(),
                    off: 0,
                },
            )
        };
        let start_gen = self.next_gen;
        if let Some(hi_node) = hi {
            self.walk(hi_node);
        }
        let hit = if kills {
            Term::default()
        } else {
            self.slice_bound(hi, hi_from_end, lent, lent)
        };
        if self.next_gen != start_gen {
            lot = Term::default();
        }
        let mut slicelen = Term::default();
        if !kills {
            slicelen = slice_len_term(lot, hit);
        }
        if self.mode == Mode::Judge {
            self.judge_slice(n, lent, lot, hit);
        }
        if !kills {
            self.checked_facts(lot, Term::default(), 0);
            self.checked_facts(hit, lent, 0);
            if lot.ok && hit.ok {
                self.add_fact_b(lot.b, hit.b, Self::sat_sub(hit.off, lot.off));
            }
            self.derived.insert(n, (slicelen, self.next_gen));
        }
        true
    }

    fn walk_call(&mut self, n: NodeId) -> bool {
        let (callee, args) = match &self.ast.nodes[n].kind {
            NodeKind::Call { callee, args, .. } => (*callee, args.clone()),
            _ => return true,
        };
        let (spec, dispatch, builtin, fv_body, default_init, fv_params, ret_types, fmt_specs) =
            if let Some(ci) = &self.ast.nodes[n].call_info {
                (
                    ci.spec,
                    ci.dispatch.clone(),
                    ci.builtin,
                    ci.fv_body,
                    ci.default_init,
                    ci.fv_params.clone(),
                    ci.ret_types.clone(),
                    ci.fmt_specs.clone(),
                )
            } else {
                (
                    None,
                    Vec::new(),
                    -1,
                    None,
                    None,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )
            };
        let mut recv: Option<NodeId> = None;
        let site = self.mode == Mode::Judge
            && builtin < 0
            && fv_body.is_none()
            && (spec.is_some() || !dispatch.is_empty());
        let mut ints: Vec<Term> = Vec::new();
        let mut slens: Vec<Term> = Vec::new();
        let gen0 = self.next_gen;

        let walk_arg = |this: &mut Self, a: NodeId, ints: &mut Vec<Term>, slens: &mut Vec<Term>| {
            this.walk(a);
            if !site {
                return;
            }
            let t = this.ast.nodes[a].expr_type;
            let is_int = is_machine_int(this.ast, t);
            let it = if is_int {
                this.term_of(Some(a))
            } else {
                Term::default()
            };
            let fits = is_int
                && t.and_then(|tid| match this.ast.types[tid].kind {
                    TypeKind::PrimInt(s) => Some(s),
                    _ => None,
                })
                .is_some_and(|s| this.no_wrap(&it, s));
            ints.push(if fits { it } else { Term::default() });
            let is_slice = matches!(this.ast.nodes[a].kind, NodeKind::SliceExpr { .. });
            let slen = if is_slice {
                this.derived
                    .get(&a)
                    .and_then(|(t, g)| if *g == this.next_gen { Some(*t) } else { None })
                    .unwrap_or_default()
            } else {
                Term::default()
            };
            slens.push(slen);
        };

        if let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind {
            recv = Some(obj);
            walk_arg(self, obj, &mut ints, &mut slens);
            if !fmt_specs.is_empty() && builtin != BuiltinKind::Format as i32 {
                self.kill_rendering();
            }
        }

        let pin_recv = self.mode != Mode::Kills
            && (builtin == BuiltinKind::Push as i32
                || builtin == BuiltinKind::Append as i32
                || builtin == BuiltinKind::Resize as i32
                || builtin == BuiltinKind::PopN as i32);
        let mut recv_pid = -1;
        let mut recv_gen = 0;
        let mut pin = |this: &mut Self, rn: NodeId| {
            recv_pid = this.place_of(rn, None, None, None);
            if recv_pid >= 0 {
                recv_gen = this.len_base(recv_pid).g;
            }
        };
        if pin_recv && let Some(r) = recv {
            pin(self, r);
        }

        let mut args_gen = Vec::new();
        for &a in &args {
            walk_arg(self, a, &mut ints, &mut slens);
            if !fmt_specs.is_empty() {
                self.kill_rendering();
            }
            args_gen.push(self.next_gen);
            if pin_recv && recv.is_none() && args_gen.len() == 1 {
                pin(self, a);
            }
        }

        let recv_moved = recv_pid >= 0 && self.len_base(recv_pid).g != recv_gen;
        let moved = site && self.next_gen != gen0;
        if moved {
            for t in &mut ints {
                *t = Term::default();
            }
            for t in &mut slens {
                *t = Term::default();
            }
        }

        if builtin >= 0 {
            if let Some(default_init) = default_init {
                let is_array_ret = ret_types
                    .first()
                    .is_some_and(|&rt| matches!(self.ast.types[rt].kind, TypeKind::Array { .. }));
                if builtin != BuiltinKind::Default as i32 || is_array_ret {
                    if self.mode != Mode::Kills {
                        let saved = std::mem::take(&mut self.flow);
                        self.loop_depth += 1;
                        self.walk(default_init);
                        self.loop_depth -= 1;
                        self.flow = saved;
                    }
                    self.strip_kills(default_init);
                } else {
                    self.walk(default_init);
                }
            }
            let rn = recv.or_else(|| args.first().copied());
            let arg0 = if recv.is_some() {
                args.first().copied()
            } else if args.len() > 1 {
                Some(args[1])
            } else {
                None
            };

            let bi = builtin;
            if bi == BuiltinKind::MoveFrom as i32 {
                if arg0.is_some_and(|a| self.has_kill_effects(a)) {
                    self.storage_write_kill(UltKind::Opaque, None, None, None);
                } else if let Some(r) = rn {
                    self.kill_arg_storage(r);
                }
            } else if bi == BuiltinKind::Push as i32 {
                self.judge_push(n, rn, recv_pid, recv_moved);
                if recv_moved {
                    self.grow_shrink_kill(rn, 0, None);
                } else {
                    self.grow_shrink_kill(rn, 1, Some(1));
                }
            } else if bi == BuiltinKind::Append as i32 {
                let st = arg0.map_or(Term::default(), |a| self.len_term_of(a));
                self.judge_append(n, rn, recv_pid, recv_moved, st);
                if recv_moved {
                    self.grow_shrink_kill(rn, 0, None);
                } else {
                    let step = (st.ok && st.b.kind == BaseKind::Zero).then_some(st.off);
                    self.grow_shrink_kill(rn, 1, step);
                }
            } else if bi == BuiltinKind::Format as i32 {
                self.grow_shrink_kill(rn, 1, None);
            } else if bi == BuiltinKind::ToBytes as i32 || bi == BuiltinKind::ThreadWait as i32 {
                if let Some(arg0) = arg0 {
                    self.grow_shrink_kill(Some(arg0), 1, None);
                }
            } else if bi == BuiltinKind::Pop as i32 {
                let lt = match rn.filter(|_| self.mode != Mode::Kills) {
                    Some(r) => self.len_term_of(r),
                    None => Term::default(),
                };
                if self.mode == Mode::Judge
                    && lt.ok
                    && self.query(Base::default(), lt.b, Self::sat_sub(lt.off, 1))
                {
                    self.ast.nodes[n].nobc = true;
                }
                if !self.ast.nodes[n].nobc {
                    self.kept_array_op(n, rn, "pop", "may find {x} empty");
                }
                self.grow_shrink_kill(rn, -1, Some(-1));
                if lt.ok && lt.b.kind != BaseKind::Zero {
                    self.add_fact_b(Base::default(), lt.b, lt.off - 1);
                }
            } else if bi == BuiltinKind::PopN as i32 {
                let fresh = self.mode != Mode::Kills && rn.is_some() && !recv_moved;
                let lt = if fresh {
                    self.len_term_of(rn.unwrap())
                } else {
                    Term::default()
                };
                let nt = if fresh && arg0.is_some() {
                    self.term_of(arg0)
                } else {
                    Term::default()
                };
                let k = (nt.ok && nt.b.kind == BaseKind::Zero && nt.off >= 0).then_some(-nt.off);
                self.judge_popn(n, rn, lt, nt);
                self.grow_shrink_kill(rn, -1, k);
                self.checked_facts(nt, lt, 0);
            } else if bi == BuiltinKind::Clear as i32 {
                let pid = self.grow_shrink_kill(rn, -1, None);
                if pid >= 0 {
                    self.exact_len_is(pid, &zterm(0));
                }
            } else if bi == BuiltinKind::Resize as i32 {
                let ai = if recv.is_some() { 0 } else { 1 };
                let countmoved = ai < args_gen.len() && args_gen[ai] != self.next_gen;
                let nt = if self.mode == Mode::Kills || countmoved || recv_moved || arg0.is_none() {
                    Term::default()
                } else {
                    self.term_of(arg0)
                };
                let pid = self.grow_shrink_kill(rn, 0, None);
                if pid >= 0 {
                    self.exact_len_is(pid, &nt);
                }
            } else if bi == BuiltinKind::Assert as i32 || bi == BuiltinKind::Assume as i32 {
                // An assumed `assert` is a proof hole: its fact discharges
                // checks as a checked one's does (effects §3.3).
                let cond = recv.or_else(|| args.first().copied()).unwrap();
                if self.mode != Mode::Kills && !self.has_kill_effects(cond) {
                    self.cond_facts(cond, true);
                }
                if let NodeKind::BoolLit(val) = self.ast.nodes[cond].kind
                    && !val
                {
                    return false;
                }
            } else if bi == BuiltinKind::Abort as i32
                || bi == BuiltinKind::Exit as i32
                || bi == BuiltinKind::NativeStackOverflowAbort as i32
            {
                return false;
            }
            return true;
        }

        if let Some(fv_body) = fv_body {
            if self.mode != Mode::Kills {
                let saved = std::mem::take(&mut self.flow);
                self.loop_depth += 1;
                for &p in &fv_params {
                    self.bump_var(p, false);
                }
                self.walk(fv_body);
                self.loop_depth -= 1;
                self.flow = saved;
            }
            for &p in &fv_params {
                self.bump_var(p, false);
            }
            self.strip_kills(fv_body);
            return true;
        }

        if site {
            let an = self.arg_nodes(n);
            self.record_call_site(n, &an, &ints, &slens, moved);
        }
        self.call_kills(n);
        true
    }
}
