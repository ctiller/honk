use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::children;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_stmts(&mut self, b: NodeId) {
        let (broken_at, mut stmts) = match &self.ast.nodes[b].kind {
            NodeKind::Block {
                broken_at, stmts, ..
            } => (*broken_at, stmts.clone()),
            _ => unreachable!(),
        };
        let (mut mutated, mut truncated) = (false, false);
        for i in 0..stmts.len() {
            if !self.reachable {
                stmts.truncate(i);
                (mutated, truncated) = (true, true);
                break;
            }
            if i as i32 == broken_at {
                self.abandon();
            }
            if let Some(bp) = self.blockpos.last_mut() {
                bp.idx = i;
            }
            if matches!(self.ast.nodes[stmts[i]].kind, NodeKind::ConstFor { .. }) {
                stmts[i] = self.expand_statements(stmts[i]);
                if let NodeKind::Block {
                    stmts: ref mut s, ..
                } = self.ast.nodes[b].kind
                {
                    s[i] = stmts[i];
                }
                Self::clear_node_memo(&mut self.mention_memo.borrow_mut(), b);
                mutated = true;
            }
            self.check_stmt(stmts[i]);
        }
        if stmts.len() as i32 == broken_at {
            self.abandon();
        }
        if let NodeKind::Block {
            stmts: ref mut s,
            tail: ref mut t,
            ..
        } = self.ast.nodes[b].kind
        {
            *s = stmts.clone();
            if !self.reachable {
                if t.is_some() {
                    mutated = true;
                    truncated = true;
                }
                *t = None;
            }
        }
        if mutated {
            let mut memo = self.mention_memo.borrow_mut();
            Self::clear_node_memo(&mut memo, b);
            if truncated {
                for bp in &self.blockpos {
                    Self::clear_node_memo(&mut memo, bp.block);
                }
                for node in self.scopes.iter().filter_map(|sc| sc.node) {
                    Self::clear_node_memo(&mut memo, node);
                }
                for pe in &self.cur.nodepath {
                    Self::clear_node_memo(&mut memo, pe.node);
                }
                if self
                    .frames
                    .last()
                    .and_then(|f| f.sf)
                    .is_some_and(|sf| self.ast.functions[sf].body == Some(b))
                {
                    memo.indexed_localfns.clear();
                    memo.callers_of.clear();
                    memo.ident_fns.clear();
                    memo.reach_by_name.clear();
                }
            }
        }
        if let Some(bp) = self.blockpos.last_mut() {
            bp.idx = stmts.len();
        }
    }

    /// Check unused declarations after the tail has had its chance to
    /// call them, while their lexical scope is still available.
    pub fn finish_block(&mut self, b: NodeId) {
        self.check_uncalled_nested(b);
        self.blockpos.pop();
    }

    pub fn escaping_continue(&self, n: NodeId) -> bool {
        if n == 0
            || matches!(
                self.ast.nodes[n].kind,
                NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
            )
        {
            return false;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::Continue) {
            return true;
        }
        let body = match self.ast.nodes[n].kind {
            NodeKind::While { body, .. }
            | NodeKind::LoopExpr { body }
            | NodeKind::ForLoop { body, .. } => Some(body),
            _ => None,
        };
        let mut hit = false;
        children(self.ast, n, |ch| {
            hit |= Some(ch) != body && self.escaping_continue(ch)
        });
        hit
    }

    pub fn exposed_later(&mut self, v: VarDefId) -> bool {
        let vframe = self.frame_of_scope((self.depth(Some(v)) - 1).max(0) as usize);
        let field_type = |tc: &mut TypeCheck, mut n: NodeId| -> Option<TypeId> {
            let mut names = Vec::new();
            while let NodeKind::Dot { obj, name, .. } = &tc.ast.nodes[n].kind {
                names.push(name.clone());
                n = *obj;
            }
            let NodeKind::Ident { name, .. } = &tc.ast.nodes[n].kind else {
                return None;
            };
            if name != &tc.ast.vardefs[v].name || names.is_empty() {
                return None;
            }
            let mut t = tc.ast.vardefs[v].ty?;
            for name_i in names.iter().rev() {
                if let TypeKind::Ref { sub, .. } = tc.ast.types[t].kind {
                    t = sub;
                }
                if !matches!(tc.ast.types[t].kind, TypeKind::Struct { .. }) {
                    return None;
                }
                let inst = tc.get_struct_inst(t);
                let st = tc.ast.structinsts[inst].st;
                let k = tc.ast.structs[st]
                    .fields
                    .iter()
                    .position(|f| f.name == *name_i)?;
                t = (*tc.ast.structinsts[inst].ftypes.get(k)?)?;
            }
            Some(t)
        };
        fn exposes(
            tc: &mut TypeCheck,
            n: NodeId,
            v_name: &str,
            field_type: &dyn Fn(&mut TypeCheck, NodeId) -> Option<TypeId>,
            seen: &mut HashSet<FnId>,
        ) -> bool {
            if n == 0 {
                return false;
            }
            if let Some(ft) = field_type(tc, n) {
                return tc.holds_plain_ref(ft);
            }
            if let NodeKind::Ident { name, .. } = &tc.ast.nodes[n].kind {
                return name == v_name;
            }
            if let NodeKind::FnDecl(sf) = tc.ast.nodes[n].kind
                && let Some(body) = tc.ast.functions[sf].body
                && tc.decl_named_later(sf)
                && seen.insert(sf)
                && tc.mentions_name(body, v_name, seen)
            {
                return true;
            }
            if let NodeKind::Call { callee, .. } = &tc.ast.nodes[n].kind {
                let cname = match &tc.ast.nodes[*callee].kind {
                    NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => Some(name.clone()),
                    _ => None,
                };
                for (_, _, sf) in cname
                    .and_then(|c| tc.nested_by_name.get(&c).cloned())
                    .into_iter()
                    .flatten()
                {
                    let f = &tc.ast.functions[sf];
                    if !seen.contains(&sf)
                        && f.is_nested
                        && !f.params.iter().any(|p| p.name == v_name)
                        && seen.insert(sf)
                        && f.body.is_some_and(|b| tc.mentions_name(b, v_name, seen))
                    {
                        return true;
                    }
                }
            }
            let mut ch_list = Vec::new();
            children(tc.ast, n, |ch| ch_list.push(ch));
            ch_list
                .into_iter()
                .any(|ch| exposes(tc, ch, v_name, field_type, seen))
        }
        let v_name = self.ast.vardefs[v].name.clone();
        let (mut exposed, mut seen) = (false, HashSet::new());
        self.later_operands(|this, n, fi| {
            if !exposed
                && this.names_frame(fi, vframe)
                && this.mentions_name(n, &v_name, &mut seen.clone())
            {
                exposed = exposes(this, n, &v_name, &field_type, &mut seen);
            }
        });
        exposed
    }

    /// Whether a function lexically between frame `fi` and `target` has a
    /// parameter `name`, so that `name` in `fi` is not `target`'s.
    pub fn shadowed_between(&self, mut fi: usize, target: usize, name: &str) -> bool {
        while fi != target {
            if self.frames[fi]
                .sf
                .is_some_and(|sf| self.ast.functions[sf].params.iter().any(|p| p.name == name))
            {
                return true;
            }
            let lf = self.frames[fi].lexframe;
            if lf < 0 {
                return false;
            }
            fi = lf as usize;
        }
        false
    }

    pub fn used_after(&mut self, mut v: VarDefId) -> bool {
        if let Some(owner) = self.ast.vardefs[v].component_owner
            && self.ast.vardefs[v].ty.is_some()
        {
            v = owner;
        }
        let key = (
            self.cur.nodepath.len(),
            self.cur
                .nodepath
                .last()
                .map_or(0, |e| e.node ^ ((e.pos as usize) << 32)),
            self.cur.renderarg,
            self.blockpos.last().map_or(0, |b| b.block ^ (b.idx << 32)),
            self.scopes.len() ^ (self.frames.len() << 32),
            self.localfns_version.get(),
        );
        let mut memo = self.mention_memo.borrow_mut();
        if memo.used_after_key != key {
            memo.used_after_key = key;
            memo.used_after_cache.clear();
        } else if let Some(&hit) = memo.used_after_cache.get(&v) {
            return hit;
        }
        drop(memo);
        let ans = self.compute_used_after(v);
        self.mention_memo
            .borrow_mut()
            .used_after_cache
            .insert(v, ans);
        ans
    }

    fn compute_used_after(&mut self, v: VarDefId) -> bool {
        let v_depth = self.depth(Some(v));
        let vframe = self.frame_of_scope((v_depth - 1).max(0) as usize);
        let v_name = self.ast.vardefs[v].name.clone();
        let mut seen = HashSet::new();
        let mentions = |tc: &TypeCheck, n: NodeId, fi: usize, seen: &mut HashSet<FnId>| {
            tc.names_frame(fi, vframe)
                && !tc.shadowed_between(fi, vframe, &v_name)
                && tc.mentions_name(n, &v_name, seen)
        };
        let mut later = false;
        self.later_operands(|this, n, fi| {
            later = later || mentions(this, n, fi, &mut seen);
        });
        if later {
            return true;
        }

        let (mut cut, mut exitat, frameidx) =
            (self.scopes.len(), usize::MAX, self.frames.len() - 1);
        if let Some(&bp) = self
            .blockpos
            .last()
            .filter(|bp| bp.scopeidx == cut - 1 && self.frame_of_scope(bp.scopeidx) == frameidx)
        {
            self.ensure_block_mentions(bp.block);
            let next = self
                .mention_memo
                .borrow()
                .blocks
                .get(&bp.block)
                .and_then(|bm| bm.next_exit.get(bp.idx).copied())
                .unwrap_or((usize::MAX, 0));
            let to = match next.1 {
                1 => Some(self.frames[frameidx].scopebase),
                2 => self.find_break_scope(false),
                _ => None,
            };
            if let Some(s) = to {
                (cut, exitat) = (s, next.0);
            }
        }
        for i in (0..self.scopes.len().min(cut)).filter(|&i| self.scopes[i].kind == ScopeKind::Loop)
        {
            if let Some(node) = self.scopes[i].node {
                let is_for_var = matches!(self.ast.nodes[node].kind, NodeKind::ForLoop { .. })
                    && (self.ast.nodes[node].vdef == Some(v)
                        || self.ast.nodes[node].idx_def == Some(v));
                if is_for_var
                    || (v_depth <= i as i32
                        && mentions(self, node, self.frame_of_scope(i), &mut seen))
                {
                    return true;
                }
            }
        }
        for k in 0..self.blockpos.len() {
            let bp = self.blockpos[k];
            if (bp.scopeidx as i32) < v_depth - 1 {
                continue;
            }
            let (fi, fr) = (
                self.frame_of_scope(bp.scopeidx),
                &self.frames[self.frame_of_scope(bp.scopeidx)],
            );
            if fr.isfunval
                && !fr.isdefault
                && bp.scopeidx == fr.scopebase
                && v_depth - 1 < bp.scopeidx as i32
                && mentions(self, bp.block, fi, &mut seen)
            {
                return true;
            }
            let exits = k + 1 == self.blockpos.len() && exitat != usize::MAX;
            if (bp.scopeidx >= cut && !exits)
                || !self.names_frame(fi, vframe)
                || self.shadowed_between(fi, vframe, &v_name)
            {
                continue;
            }
            let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[bp.block].kind else {
                continue;
            };
            let (nstmts, tail) = (stmts.len(), *tail);
            let limit = if exits { exitat.min(nstmts) } else { nstmts };
            if let Some(hit) = self.block_mentions_in_range(bp.block, bp.idx, limit, &v_name) {
                if hit {
                    return true;
                }
                continue;
            }
            let end = if exits {
                (exitat + 1).min(nstmts)
            } else {
                nstmts
            };
            let NodeKind::Block { stmts, .. } = &self.ast.nodes[bp.block].kind else {
                continue;
            };
            if (bp.idx + 1 < end
                && stmts[bp.idx + 1..end]
                    .iter()
                    .any(|&s| mentions(self, s, fi, &mut seen)))
                || ((!exits || exitat == nstmts)
                    && bp.idx < nstmts
                    && tail.is_some_and(|t| mentions(self, t, fi, &mut seen)))
            {
                return true;
            }
        }
        false
    }

    pub fn check_stmt(&mut self, n: NodeId) {
        let saved_dst = std::mem::take(&mut self.curdst);
        let saved_inreturn = std::mem::replace(&mut self.inreturn, false);
        let pushed = self.descend(n);
        if self.reachable
            && let Some(reads) = self.ast.surface.ghost_reads.get(&n)
        {
            let reads = reads.clone();
            self.check_ghost_reads(&reads);
        }
        match &self.ast.nodes[n].kind {
            NodeKind::VarDecl { .. } => self.check_var_decl(n, false),
            NodeKind::Assign { .. } => {
                self.check_assign(n);
                if self.catch.frames > 0 {
                    self.note_assign_fail(n);
                }
            }
            NodeKind::IncDec { .. } => {
                self.check_inc_dec(n);
                if self.catch.frames > 0 {
                    self.note_assign_fail(n);
                }
            }
            NodeKind::FnDecl(_) => self.declare_local_fn(n),
            NodeKind::Defer(_) => self.check_defer(n),
            _ => self.check_stmt_expr(n),
        }
        if pushed {
            self.ascend(n);
        }
        self.inreturn = saved_inreturn;
        self.curdst = saved_dst;
    }
}
