use std::collections::{BTreeMap, BTreeSet};

use crate::ast::*;
use crate::bce::nodes_mark_expr::*;
use crate::bce::state::*;
use crate::builtins::BuiltinKind;
use crate::clone::walk::returns_to;
use crate::token::TType;

impl<'a> Bce<'a> {
    fn slice_len_opt(&self, n: NodeId) -> Term {
        self.derived
            .get(&n)
            .filter(|(_, g)| *g == self.next_gen)
            .map_or(Term::default(), |&(t, _)| t)
    }

    fn elem_write_lval(&mut self, lhs: NodeId, lt: Option<TypeId>) -> bool {
        if Self::holds_len(self.ast, lt, false, true, 0) {
            self.element_lval_kill(lhs);
        }
        if Self::holds_ref(self.ast, lt) {
            let (k, u) = self.chain_ult(lhs, true);
            self.ref_slot_write_kill(k, u, None);
        }
        true
    }

    pub fn walk_block(&mut self, n: NodeId) -> bool {
        let (stmts, tail) = match &self.ast.nodes[n].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return true,
        };
        let mut defers = false;
        for &st in &stmts {
            if !self.walk(st) {
                return false;
            }
            defers = defers || matches!(self.ast.nodes[st].kind, NodeKind::Defer(_));
        }
        if let Some(t) = tail {
            self.walk(t);
        }
        if defers {
            for &st in &stmts {
                if let NodeKind::Defer(b) = self.ast.nodes[st].kind {
                    self.strip_kills(b);
                }
            }
        }
        true
    }

    pub fn walk_if_expr(&mut self, n: NodeId) -> bool {
        let (cond, then_b, else_b) = match self.ast.nodes[n].kind {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => (cond, then_b, else_b),
            _ => return true,
        };
        self.walk(cond);
        if self.mode == Mode::Kills {
            self.walk(then_b);
            else_b.map(|eb| self.walk(eb));
            return true;
        }
        let killfree = !self.has_kill_effects(cond);
        let base = self.flow.clone();
        if killfree {
            self.cond_facts(cond, true);
        }
        let fellthen = self.walk(then_b);
        let mut thenf = std::mem::take(&mut self.flow);
        self.flow = base;
        if killfree {
            self.cond_facts(cond, false);
        }
        let fellelse = else_b.is_none_or(|eb| self.walk(eb));
        self.derived.remove(&n);
        if !fellthen && !fellelse {
            return false;
        }
        if fellthen && !fellelse {
            self.flow = thenf;
            return true;
        }
        if !fellthen {
            return true;
        }
        let expr_type = self.ast.nodes[n].expr_type;
        let mut val = Vec::new();
        if let Some(eb) = else_b
            && is_machine_int(self.ast, expr_type)
        {
            let et = self.term_of(Some(eb));
            std::mem::swap(&mut thenf, &mut self.flow);
            let tt = self.term_of(Some(then_b));
            let ok = self.cmp_admissible(&tt);
            std::mem::swap(&mut thenf, &mut self.flow);
            if ok && self.cmp_admissible(&et) {
                let p = self.index_type_term(expr_type);
                val.push(Phi {
                    p: if p.ok { p.b } else { self.tmp_base() },
                    ta: tt,
                    tb: et,
                });
            }
        }
        let cur_flow = std::mem::take(&mut self.flow);
        self.flow = self.meet(&thenf, &cur_flow, &val);
        if let Some(&Phi { p, .. }) = val.first() {
            self.derived.insert(n, (zterm_b(p), self.next_gen));
        }
        true
    }

    pub fn walk_match_expr(&mut self, n: NodeId) -> bool {
        let (scrutinee, arms) = match &self.ast.nodes[n].kind {
            NodeKind::MatchExpr { scrutinee, arms } => (*scrutinee, arms.clone()),
            _ => return true,
        };
        self.walk(scrutinee);
        if self.mode == Mode::Kills {
            for arm in &arms {
                if let Some(b) = arm.binder {
                    self.bump_var(b, false);
                }
                if let Some(body) = arm.body {
                    self.walk(body);
                }
            }
            return true;
        }
        let st = self.term_of(Some(scrutinee));
        let admissible = st.ok
            && self.cmp_admissible(&st)
            && is_machine_int(self.ast, self.ast.nodes[scrutinee].expr_type);
        let base = self.flow.clone();
        let mut acc = Flow::default();
        let mut anyfell = false;
        for arm in &arms {
            self.flow = base.clone();
            if admissible
                && arm.pat.as_ref().is_some_and(|p| !p.is_wildcard)
                && !arm.ranges.is_empty()
            {
                let lo = arm.ranges.iter().map(|r| r.lo).min().unwrap_or(0);
                let hi = arm.ranges.iter().map(|r| r.hi).max().unwrap_or(0);
                self.add_fact_b(Base::default(), st.b, Self::sat_sub(st.off, lo));
                self.add_fact_b(st.b, Base::default(), Self::sat_sub(hi, st.off));
            }
            if let Some(body) = arm.body
                && self.walk(body)
            {
                acc = if anyfell {
                    let cur_flow = std::mem::take(&mut self.flow);
                    self.meet(&acc, &cur_flow, &[])
                } else {
                    std::mem::take(&mut self.flow)
                };
                anyfell = true;
            }
        }
        if !anyfell {
            self.flow = base;
            return false;
        }
        self.flow = acc;
        true
    }

    pub fn walk_early_block(&mut self, n: NodeId) -> bool {
        let NodeKind::EarlyBlock(body) = self.ast.nodes[n].kind else {
            return true;
        };
        if self.mode == Mode::Kills {
            self.walk(body);
            return true;
        }
        if !self.has_breaks(body) {
            return self.walk(body);
        }
        let entry = self.flow.clone();
        self.walk(body);
        self.flow = entry;
        self.strip_kills(body);
        true
    }

    pub fn walk_while(&mut self, n: NodeId) -> bool {
        let (cond, body) = match self.ast.nodes[n].kind {
            NodeKind::While { cond, body } => (cond, body),
            _ => return true,
        };
        let mut hr = Vec::new();
        let mut hf = Vec::new();
        self.loop_depth += 1;
        if self.mode == Mode::Kills {
            self.walk(cond);
            self.walk(body);
        } else {
            self.loop_view_refs(body, Some(cond), &mut hr, &mut hf);
            self.ast.nodes[n].hoist_refs = hr;
            self.ast.nodes[n].hoist_fields = hf;
            self.strip_kills(cond);
            self.strip_kills(body);
            let condbreaks = self.has_breaks(cond);
            let top = if condbreaks {
                self.flow.clone()
            } else {
                Flow::default()
            };
            self.walk(cond);
            let (exitf, killfree) = (self.flow.clone(), !self.has_kill_effects(cond));
            if killfree {
                self.cond_facts(cond, true);
            }
            self.walk(body);
            if condbreaks {
                self.flow = top;
            } else {
                self.flow = exitf;
                if self.has_breaks(body) {
                    self.strip_kills(body);
                } else if killfree {
                    self.cond_facts(cond, false);
                }
            }
        }
        self.loop_depth -= 1;
        true
    }

    pub fn walk_loop_expr(&mut self, n: NodeId) -> bool {
        let NodeKind::LoopExpr { body } = self.ast.nodes[n].kind else {
            return true;
        };
        let mut hr = Vec::new();
        let mut hf = Vec::new();
        self.loop_depth += 1;
        if self.mode == Mode::Kills {
            self.walk(body);
        } else {
            self.loop_view_refs(body, None, &mut hr, &mut hf);
            self.ast.nodes[n].hoist_refs = hr;
            self.ast.nodes[n].hoist_fields = hf;
            self.strip_kills(body);
            let exitf = self.flow.clone();
            self.walk(body);
            self.flow = exitf;
        }
        self.loop_depth -= 1;
        true
    }

    pub fn walk_for_loop(&mut self, n: NodeId) -> bool {
        let (iter, body) = match self.ast.nodes[n].kind {
            NodeKind::ForLoop { iter, body, .. } => (iter, body),
            _ => return true,
        };
        let (ik, vdef, idx_def) = (
            self.ast.nodes[n].iter_kind,
            self.ast.nodes[n].vdef,
            self.ast.nodes[n].idx_def,
        );
        let mut hr = Vec::new();
        let mut hf = Vec::new();

        if self.mode == Mode::Kills {
            self.walk(iter);
            self.loop_depth += 1;
            if let Some(v) = vdef {
                self.bump_var(v, false)
            }
            if let Some(i) = idx_def {
                self.bump_var(i, false)
            }
            self.walk(body);
            self.loop_depth -= 1;
            return true;
        }

        let (mut lot, mut hit) = (Term::default(), Term::default());
        if ik == 0 {
            if let NodeKind::RangeExpr { lo, hi } = self.ast.nodes[iter].kind {
                self.walk(lo);
                lot = adm_term(self, lo);
                let start_gen = self.next_gen;
                self.walk(hi);
                hit = adm_term(self, hi);
                if self.next_gen != start_gen && lot.b.kind != BaseKind::Zero {
                    lot = Term::default();
                }
            }
        } else {
            self.walk(iter);
            if ik == 1 {
                lot = zterm(0);
                hit = adm_term(self, iter);
            }
        }

        let (mut pushpids, mut prelens) = (Vec::<(i32, i64)>::new(), Vec::<Term>::new());
        let (body_stmts, body_tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (Vec::new(), None),
        };

        if (ik == 0 || ik == 1) && body_tail.is_none() && !self.has_iteration_jumps(body) {
            let pushed: Vec<i32> = body_stmts
                .iter()
                .map(|&st| {
                    let bi = self.ast.nodes[st]
                        .call_info
                        .as_ref()
                        .map_or(-1, |c| c.builtin);
                    let pan = self.arg_nodes(st);
                    if bi == BuiltinKind::Push as i32
                        && pan.len() == 2
                        && !self.has_kill_effects(pan[1])
                    {
                        self.place_of(pan[0], None, None, None)
                    } else {
                        -1
                    }
                })
                .collect();
            let (mut counts, mut other_bumps) =
                (BTreeMap::<i32, i64>::new(), BTreeSet::<i32>::new());
            for (i, &st) in body_stmts.iter().enumerate() {
                let mut bumps = BTreeSet::new();
                self.summarize_into(st, &mut bumps);
                if pushed[i] >= 0 {
                    *counts.entry(pushed[i]).or_default() += 1;
                    bumps.remove(&pushed[i]);
                }
                other_bumps.extend(bumps);
            }
            for (pid, k) in counts {
                if !other_bumps.contains(&pid) {
                    pushpids.push((pid, k));
                    prelens.push(zterm_b(self.len_base(pid)));
                }
            }
        }

        if self.mode == Mode::Judge && (ik == 2 || ik == 3) {
            let pid = match self.place_of(iter, None, None, None) {
                p if p >= 0 => p,
                _ => self.elem_place_of(iter),
            };
            if pid >= 0 {
                let mut kills = BTreeSet::new();
                self.summarize_into(body, &mut kills);
                self.ast.nodes[n].fixed_len = !kills.contains(&pid);
            }
        }

        let iv = if ik == 2 || ik == 3 { idx_def } else { vdef };
        let mut stepped = Vec::new();
        if let Some(iv_def) = iv
            && Self::int_base_var(self.ast, Some(iv_def))
            && !self.ast.vardefs[iv_def].captured
            && !self.addrof.contains(&iv_def)
        {
            let start = if ik == 2 || ik == 3 { zterm(0) } else { lot };
            if start.ok && self.cmp_admissible(&start) {
                stepped = self
                    .step_counters(body)
                    .into_iter()
                    .filter_map(|v| {
                        let vb = self.var_base(v);
                        let c = Self::sat_sub(self.dist(vb, start.b), start.off);
                        Self::small_off(c).then_some((v, c))
                    })
                    .collect();
            }
        }

        self.loop_depth += 1;
        self.loop_view_refs(body, Some(iter), &mut hr, &mut hf);
        self.ast.nodes[n].hoist_refs = hr;
        self.ast.nodes[n].hoist_fields = hf;
        self.strip_kills(body);

        if ik == 2 || ik == 3 {
            lot = zterm(0);
            hit = self.len_term_of(iter);
            if self.mode == Mode::Judge {
                self.ast.nodes[n].len_bound = -1;
                self.ast.nodes[n].len_exact = false;
                let up = if hit.ok {
                    self.dist(hit.b, Base::default())
                } else {
                    Self::INF
                };
                let ub = match up {
                    Self::INF => Self::INF,
                    u => Self::sat_add(u, hit.off),
                };
                if (0..Self::LEN_MAX).contains(&ub) {
                    self.ast.nodes[n].len_bound = ub;
                    self.ast.nodes[n].len_exact =
                        self.query(Base::default(), hit.b, Self::sat_sub(hit.off, ub));
                }
            }
        }

        let exitf = self.flow.clone();
        if let Some(iv_def) = iv {
            let vb = self.var_base(iv_def);
            if lot.ok {
                self.add_fact_b(lot.b, vb, Self::sat_sub(0, lot.off));
            }
            if hit.ok {
                self.add_fact_b(vb, hit.b, Self::sat_sub(hit.off, 1));
            }
            for &(v, c) in &stepped {
                let vb_other = self.var_base(v);
                self.add_fact_b(vb_other, vb, c);
            }
        }
        if (ik == 0 || ik == 1)
            && let Some(id_def) = idx_def
        {
            let idx_b = self.var_base(id_def);
            self.add_fact_b(Base::default(), idx_b, 0);
        }
        self.walk(body);
        self.flow = exitf;
        self.loop_depth -= 1;

        if !pushpids.is_empty() {
            let iters = if ik == 1 {
                hit
            } else if lot.ok && hit.ok && lot.b == hit.b {
                zterm(Self::sat_sub(hit.off, lot.off))
            } else if lot.ok && hit.ok && lot.b.kind == BaseKind::Zero {
                Term {
                    ok: true,
                    b: hit.b,
                    off: Self::sat_sub(hit.off, lot.off),
                }
            } else {
                Term::default()
            };
            if iters.ok
                && self.cmp_admissible(&iters)
                && self.query(Base::default(), iters.b, iters.off)
            {
                for (i, &(pid, k)) in pushpids.iter().enumerate() {
                    let (pre, post) = (prelens[i], self.len_base(pid));
                    if iters.b.kind == BaseKind::Zero {
                        let (mut total, mut m) = (iters.off, 1i64);
                        while m < k && total != Self::INF {
                            total = Self::sat_add(total, iters.off);
                            m += 1;
                        }
                        if total != Self::INF {
                            self.add_fact_b(post, pre.b, total);
                            self.add_fact_b(pre.b, post, Self::sat_sub(0, total));
                        }
                    } else if k == 1 {
                        self.add_fact_b(iters.b, post, Self::sat_sub(0, iters.off));
                        if self.query(pre.b, Base::default(), 0) {
                            self.add_fact_b(post, iters.b, iters.off);
                        }
                    }
                }
            }
        }
        true
    }

    pub fn walk_inline_block(&mut self, n: NodeId) -> bool {
        let (sf, body) = match self.ast.nodes[n].kind {
            NodeKind::InlineBlock { sf, body, .. } => (sf, body),
            _ => return true,
        };
        if self.mode == Mode::Kills {
            self.walk(body);
            return true;
        }
        let (stmts, tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (Vec::new(), None),
        };
        let last = stmts.last().copied();
        let lastret = last.is_some_and(|l| {
            matches!(self.ast.nodes[l].kind, NodeKind::Return { .. })
                && self.ast.nodes[l].target == Some(sf)
        });
        let ret_to = |node| returns_to(self.ast, node, sf);
        let early = (stmts.len() > 1 && stmts[..stmts.len() - 1].iter().any(|&st| ret_to(st)))
            || last.is_some_and(|l| {
                if lastret {
                    match &self.ast.nodes[l].kind {
                        NodeKind::Return { vals, .. } => vals.iter().any(|&v| ret_to(v)),
                        _ => false,
                    }
                } else {
                    ret_to(l)
                }
            })
            || tail.is_some_and(ret_to);
        if !early {
            self.walk(body);
            return true;
        }
        let entry = self.flow.clone();
        self.walk(body);
        self.flow = entry;
        self.strip_kills(body);
        true
    }

    pub fn walk_var_decl(&mut self, n: NodeId) -> bool {
        let (inits, defs) = match &self.ast.nodes[n].kind {
            NodeKind::VarDecl { inits, .. } => (inits.clone(), self.ast.nodes[n].defs.clone()),
            _ => return true,
        };
        for &i in &inits {
            self.walk(i);
        }
        if defs.len() == 1 && inits.len() == 1 {
            let (v, init) = (defs[0], inits[0]);
            let v_ty = self.ast.vardefs[v].ty;
            let (is_a, is_sl) = (is_arr(self.ast, v_ty), is_slice(self.ast, v_ty));
            let is_ref_sl = v_ty.is_some_and(|t| self.ast.types[t].is_ref_or_slice());
            let lt = if self.mode == Mode::Kills {
                Term::default()
            } else if is_a {
                self.fresh_len_of(init)
            } else if is_sl && matches!(self.ast.nodes[init].kind, NodeKind::SliceExpr { .. }) {
                self.slice_len_opt(init)
            } else if is_ref_sl {
                self.bound_len_of(init)
            } else {
                Term::default()
            };
            if Self::int_base_var(self.ast, Some(v)) {
                self.set_var(v, init, true);
            } else if self.loop_depth > 0 && is_ref_sl {
                self.rebind_kill(v);
            } else if self.loop_depth > 0
                && let Some(tid) = v_ty
                && !matches!(
                    self.ast.types[tid].kind,
                    TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::PrimInt(_)
                )
            {
                self.storage_write_kill(UltKind::Owned, Some(v), Some(v), None);
            }
            let pid = self.place_of_var(Some(v));
            if lt.ok && pid >= 0 {
                self.exact_len_is(pid, &lt);
            }
            if self.mode != Mode::Kills && is_sl {
                let cap = Self::decl_cap(self.ast, init);
                if cap >= 0 && pid >= 0 {
                    self.add_fact_b(self.len_base(pid), Base::default(), cap);
                }
            }
        } else {
            for d in defs {
                self.var_kill_write(d);
            }
        }
        true
    }

    pub fn walk_assign(&mut self, n: NodeId) -> bool {
        let (op, lhs, rhs) = match self.ast.nodes[n].kind {
            NodeKind::Assign { op, lhs, rhs } => (op, lhs, rhs),
            _ => return true,
        };
        self.walk_lval_parts(lhs);
        let start_gen = self.next_gen;
        self.walk(rhs);

        if op == TType::DotAssign {
            let ch = self.chain_of(lhs);
            if matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. })
                && ch.kind == ChainKind::Ok
            {
                if let Some(r) = ch.root {
                    self.rebind_kill(r);
                }
                if self.mode != Mode::Kills {
                    let lt = self.bound_len_of(rhs);
                    let pid = self.place_of_var(ch.root);
                    if lt.ok && pid >= 0 {
                        self.exact_len_is(pid, &lt);
                    }
                }
                return true;
            }
            let (k, u) = self.chain_ult(lhs, true);
            self.ref_slot_write_kill(k, u, ch.root);
            return true;
        }

        if self.ast.nodes[n].pointee {
            self.pointee_write_kill(lhs, ref_sub(self.ast, self.ast.nodes[lhs].expr_type));
            return true;
        }

        if let NodeKind::Ident { .. } = self.ast.nodes[lhs].kind {
            let Some(v) = self.ast.nodes[lhs].vdef else {
                return true;
            };
            if Self::int_base_var(self.ast, Some(v)) {
                if op == TType::Assign {
                    self.set_var(v, rhs, false);
                } else if op == TType::PlusEq || op == TType::MinusEq {
                    let lit = match self.ast.nodes[rhs].kind {
                        NodeKind::IntLit {
                            val, is_uns: false, ..
                        } if Self::small_off(val) => Some(val),
                        _ => None,
                    };
                    if let Some(val) = lit {
                        if self.shift_var(v, if op == TType::PlusEq { val } else { -val })
                            && self.mode == Mode::Judge
                        {
                            self.ast.nodes[n].nobc = true;
                        }
                    } else if self.is_unit_step(n, v) {
                        if self.step_write(v) && self.mode == Mode::Judge {
                            self.ast.nodes[n].nobc = true;
                        }
                    } else {
                        let sum_node = (self.next_gen == start_gen).then(|| self.compound_sum(n));
                        if let Some(sn) = sum_node
                            && self.mode == Mode::Judge
                        {
                            let t = self.term_of(Some(sn));
                            if self.no_wrap(&t, self.var_storage(v)) {
                                self.ast.nodes[n].nobc = true;
                            }
                        }
                        self.set_write(v, sum_node, false);
                    }
                } else {
                    self.var_kill_write(v);
                }
                return true;
            }

            let t = self.ast.vardefs[v].ty;
            let (is_a, is_sl) = (is_arr(self.ast, t), is_slice(self.ast, t));
            let fresh = if self.mode != Mode::Kills && op == TType::Assign {
                if is_a {
                    self.fresh_len_of(rhs)
                } else if is_sl {
                    if matches!(self.ast.nodes[rhs].kind, NodeKind::SliceExpr { .. }) {
                        self.slice_len_opt(rhs)
                    } else {
                        self.bound_len_of(rhs)
                    }
                } else {
                    Term::default()
                }
            } else {
                Term::default()
            };
            if is_sl {
                self.slot_write_kill(UltKind::Owned, Some(v));
            } else if let Some(tid) = t
                && !matches!(
                    self.ast.types[tid].kind,
                    TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::PrimInt(_)
                )
            {
                self.storage_write_kill(UltKind::Owned, Some(v), Some(v), None);
            }
            let pid = self.place_of_var(Some(v));
            if fresh.ok && pid >= 0 {
                self.exact_len_is(pid, &fresh);
            }
            return true;
        }

        let lt = self.ast.nodes[lhs].expr_type;
        let ch = self.chain_of(lhs);
        if matches!(self.ast.nodes[lhs].kind, NodeKind::Index { .. }) || ch.kind == ChainKind::Index
        {
            return self.elem_write_lval(lhs, lt);
        }
        if lt.is_some() && !Self::holds_len(self.ast, lt, true, true, 0) {
            return true;
        }
        if ch.kind == ChainKind::Fail || ch.root.is_none() {
            self.storage_write_kill(UltKind::Opaque, None, None, None);
        } else if !ch.any_cross {
            self.storage_write_kill(UltKind::Owned, ch.root, ch.root, None);
        } else if ch.root_only_cross {
            let (k, u) = self.ult_of_w(ch.root, false);
            self.storage_write_kill(k, u, ch.root, None);
        } else {
            self.storage_write_kill(UltKind::Opaque, None, ch.root, None);
        }
        true
    }

    pub fn walk_inc_dec(&mut self, n: NodeId) -> bool {
        let NodeKind::IncDec { op, lhs } = self.ast.nodes[n].kind else {
            return true;
        };
        self.walk_lval_parts(lhs);
        let sub = ref_sub(self.ast, self.ast.nodes[lhs].expr_type);
        if sub.is_some() {
            self.pointee_write_kill(lhs, sub);
            return true;
        }
        if let (NodeKind::Ident { .. }, Some(v)) =
            (&self.ast.nodes[lhs].kind, self.ast.nodes[lhs].vdef)
        {
            if Self::int_base_var(self.ast, Some(v)) {
                if self.shift_var(v, if op == TType::Inc { 1 } else { -1 })
                    && self.mode == Mode::Judge
                {
                    self.ast.nodes[n].nobc = true;
                }
            } else {
                self.var_kill_write(v);
            }
        }
        true
    }

    pub fn walk_return(&mut self, n: NodeId) -> bool {
        if let NodeKind::Return { ref vals, .. } = self.ast.nodes[n].kind {
            for v in vals.clone() {
                self.walk(v);
            }
        }
        false
    }

    pub fn walk_break(&mut self, n: NodeId) -> bool {
        if let NodeKind::Break(Some(v)) = self.ast.nodes[n].kind {
            self.walk(v);
        }
        false
    }

    pub fn walk_defer(&mut self, n: NodeId) -> bool {
        let NodeKind::Defer(body) = self.ast.nodes[n].kind else {
            return true;
        };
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
}
