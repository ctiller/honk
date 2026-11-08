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

    fn clear_node_memo(memo: &mut MentionCache, n: NodeId) {
        if n < memo.nodes.len() {
            memo.nodes[n] = None;
        }
        if n < memo.blocks.len() {
            memo.blocks[n] = None;
        }
        memo.used_after_cache.clear();
    }

    /// Whether `n` names `name`: an identifier of that name, or a nested
    /// function `n` declares or calls (one that can see the caller's
    /// variable) whose body does.
    pub fn truncate_localfns(&mut self, len: usize) {
        if len >= self.localfns.len() {
            return;
        }
        {
            let mut memo = self.mention_memo.borrow_mut();
            if len < memo.indexed_localfns.len() {
                while memo.indexed_localfns.len() > len {
                    let sf = memo.indexed_localfns.pop().unwrap();
                    let f = &self.ast.functions[sf];
                    if f.is_nested
                        && let Some(body) = f.body
                        && let Some(Some(bm)) = memo.nodes.get(body).cloned()
                    {
                        for &id in &bm.idents {
                            let is_param = f
                                .params
                                .iter()
                                .any(|p| memo.sym_to_id.get(&p.name) == Some(&id));
                            if !is_param && let Some(v) = memo.ident_fns.get_mut(&id) {
                                v.pop();
                            }
                        }
                        for &c in &bm.callees {
                            memo.callers_of.get_mut(&c).map(Vec::pop);
                        }
                    }
                }
                memo.reach_by_name.clear();
            }
        }
        for &(_, sf) in &self.localfns[len..] {
            self.nested_by_name
                .get_mut(&self.ast.functions[sf].name)
                .map(Vec::pop);
        }
        self.localfns.truncate(len);
        self.localfns_version.set(self.localfns_version.get() + 1);
    }

    /// Memoized per node `n`: collects all identifiers and callees in `n` once,
    /// then checks `name` directly and through any in-scope nested functions
    /// whose bodies transitively mention `name`.
    pub fn mentions_name(&self, n: NodeId, name: &str, _seen: &mut HashSet<FnId>) -> bool {
        self.ensure_node_mentions(n);
        let (sym, has_callees) = {
            let memo = self.mention_memo.borrow();
            let Some(&sym) = memo.sym_to_id.get(name) else {
                return false;
            };
            let m = memo.nodes[n].as_ref().unwrap();
            if m.idents.binary_search(&sym).is_ok() {
                return true;
            }
            (sym, !m.callees.is_empty())
        };
        if !has_callees || !self.prepare_reach_for_sym(sym, name) {
            return false;
        }
        let memo = self.mention_memo.borrow();
        let m = memo.nodes[n].as_ref().unwrap();
        memo.reach_by_name[&sym]
            .iter()
            .any(|c| m.callees.binary_search(c).is_ok())
    }

    fn prepare_reach_for_sym(&self, sym: u32, name: &str) -> bool {
        if self.localfns.is_empty() {
            return false;
        }
        self.sync_localfns_index();
        let has_seeds = self
            .mention_memo
            .borrow()
            .ident_fns
            .get(&sym)
            .is_some_and(|s| !s.is_empty());
        if !has_seeds {
            return false;
        }
        self.ensure_reach_for_sym(sym, name);
        !self.mention_memo.borrow().reach_by_name[&sym].is_empty()
    }

    fn sync_localfns_index(&self) {
        let start = self.mention_memo.borrow().indexed_localfns.len();
        if start >= self.localfns.len() {
            return;
        }
        for &(_, sf) in &self.localfns[start..] {
            if let Some(body) = self.ast.functions[sf]
                .body
                .filter(|_| self.ast.functions[sf].is_nested)
            {
                self.ensure_node_mentions(body);
            }
        }
        let mut memo = self.mention_memo.borrow_mut();
        for &(_, sf) in &self.localfns[start..] {
            memo.indexed_localfns.push(sf);
            let f = &self.ast.functions[sf];
            let Some(body) = f.body.filter(|_| f.is_nested) else {
                continue;
            };
            let bm = memo.nodes[body].as_ref().unwrap().clone();
            for &id in &bm.idents {
                let is_param = f
                    .params
                    .iter()
                    .any(|p| memo.sym_to_id.get(&p.name) == Some(&id));
                if !is_param {
                    memo.ident_fns.entry(id).or_default().push(sf);
                }
            }
            for &c in &bm.callees {
                memo.callers_of.entry(c).or_default().push(sf);
            }
        }
        memo.reach_by_name.clear();
    }

    fn ensure_reach_for_sym(&self, sym: u32, name: &str) {
        let mut memo = self.mention_memo.borrow_mut();
        if memo.reach_by_name.contains_key(&sym) {
            return;
        }
        let mut work: Vec<FnId> = memo.ident_fns.get(&sym).cloned().unwrap_or_default();
        let mut reaching: HashSet<FnId> = work.iter().copied().collect();
        while let Some(callee_sf) = work.pop() {
            let cname = self.ast.functions[callee_sf].name.as_str();
            if let Some(&csym) = memo.sym_to_id.get(cname)
                && let Some(callers) = memo.callers_of.get(&csym)
            {
                for &caller_sf in callers {
                    if !self.ast.functions[caller_sf]
                        .params
                        .iter()
                        .any(|p| p.name == name)
                        && reaching.insert(caller_sf)
                    {
                        work.push(caller_sf);
                    }
                }
            }
        }
        let mut syms: Vec<u32> = reaching
            .into_iter()
            .filter_map(|sf| memo.sym_to_id.get(&self.ast.functions[sf].name).copied())
            .collect();
        syms.sort_unstable();
        syms.dedup();
        memo.reach_by_name.insert(sym, syms);
    }

    fn ensure_node_mentions(&self, n: NodeId) {
        if self
            .mention_memo
            .borrow()
            .nodes
            .get(n)
            .is_some_and(Option::is_some)
        {
            return;
        }
        let (mut m, mut seen) = (NodeMentions::default(), HashSet::new());
        self.visit_mentions_in(n, &mut seen, &mut |id| m.idents.push(id), &mut |c| {
            m.callees.push(c)
        });
        for v in [&mut m.idents, &mut m.callees] {
            v.sort_unstable();
            v.dedup();
        }
        let mut memo = self.mention_memo.borrow_mut();
        if memo.nodes.len() <= n {
            memo.nodes
                .resize_with(self.ast.nodes.len().max(n + 1), || None);
        }
        memo.nodes[n] = Some(m);
    }

    fn visit_mentions_in(
        &self,
        n: NodeId,
        seen: &mut HashSet<FnId>,
        on_ident: &mut dyn FnMut(u32),
        on_callee: &mut dyn FnMut(u32),
    ) {
        if let Some(Some(cached)) = self.mention_memo.borrow().nodes.get(n) {
            cached.idents.iter().for_each(|&id| on_ident(id));
            cached.callees.iter().for_each(|&c| on_callee(c));
            return;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::Block { .. }) {
            self.ensure_block_mentions(n);
            let memo = self.mention_memo.borrow();
            let cached_b = memo.blocks[n].as_ref().unwrap();
            cached_b.idents.iter().for_each(|&(id, _, _)| on_ident(id));
            cached_b.callees.iter().for_each(|&(c, _, _)| on_callee(c));
            return;
        }
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { name, .. } => on_ident(self.mention_memo.borrow_mut().intern(name)),
            NodeKind::FnDecl(sf) if seen.insert(*sf) => {
                if let Some(body) = self.ast.functions[*sf].body {
                    self.ensure_node_mentions(body);
                    let memo = self.mention_memo.borrow();
                    let bm = memo.nodes[body].as_ref().unwrap();
                    bm.idents.iter().for_each(|&id| on_ident(id));
                    bm.callees.iter().for_each(|&c| on_callee(c));
                }
            }
            NodeKind::Call { callee, .. } => {
                if let NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } =
                    &self.ast.nodes[*callee].kind
                {
                    on_callee(self.mention_memo.borrow_mut().intern(name));
                }
            }
            _ => {}
        }
        children(self.ast, n, |ch| {
            self.visit_mentions_in(ch, seen, on_ident, on_callee)
        });
    }

    fn ensure_block_mentions(&self, b: NodeId) {
        if self
            .mention_memo
            .borrow()
            .blocks
            .get(b)
            .is_some_and(Option::is_some)
        {
            return;
        }
        let mut bm = BlockMentions::default();
        if let NodeKind::Block { stmts, tail, .. } = &self.ast.nodes[b].kind {
            let mut add_item = |item: NodeId, idx: usize| {
                self.ensure_node_mentions(item);
                let memo = self.mention_memo.borrow();
                let m = memo.nodes[item].as_ref().unwrap();
                bm.idents.extend(m.idents.iter().map(|&id| (id, idx, idx)));
                bm.callees.extend(m.callees.iter().map(|&c| (c, idx, idx)));
            };
            for (idx, &stmt) in stmts.iter().enumerate() {
                add_item(stmt, idx);
            }
            if let Some(t) = *tail {
                add_item(t, stmts.len());
            }
            let merge_spans = |v: &mut Vec<(u32, usize, usize)>| {
                v.sort_unstable();
                let mut w = 0usize;
                for r in 0..v.len() {
                    if w > 0 && v[w - 1].0 == v[r].0 {
                        v[w - 1].2 = v[r].2;
                    } else {
                        v[w] = v[r];
                        w += 1;
                    }
                }
                v.truncate(w);
            };
            merge_spans(&mut bm.idents);
            merge_spans(&mut bm.callees);
            let exit_kind = |n: NodeId| match self.ast.nodes[n].kind {
                NodeKind::Return { .. } => 1u8,
                NodeKind::Break(_) => 2u8,
                _ => 0u8,
            };
            let mut cur_exit = match tail.filter(|&t| !self.escaping_continue(t)) {
                Some(t) if exit_kind(t) != 0 => (stmts.len(), exit_kind(t)),
                _ => (usize::MAX, 0u8),
            };
            bm.next_exit = vec![(usize::MAX, 0); stmts.len()];
            for idx in (0..stmts.len()).rev() {
                let s = stmts[idx];
                if self.escaping_continue(s) {
                    cur_exit = (usize::MAX, 0);
                } else {
                    bm.next_exit[idx] = cur_exit;
                    if exit_kind(s) != 0 {
                        cur_exit = (idx, exit_kind(s));
                    }
                }
            }
        }
        let mut memo = self.mention_memo.borrow_mut();
        if memo.blocks.len() <= b {
            memo.blocks
                .resize_with(self.ast.nodes.len().max(b + 1), || None);
        }
        memo.blocks[b] = Some(bm);
    }

    fn block_mentions_in_range(
        &self,
        b: NodeId,
        after_idx: usize,
        limit: usize,
        name: &str,
    ) -> Option<bool> {
        if after_idx >= limit {
            return Some(false);
        }
        self.ensure_block_mentions(b);
        let mut uncertain = false;
        let check_span = |spans: &[(u32, usize, usize)], k: u32, unc: &mut bool| -> bool {
            let Ok(pos) = spans.binary_search_by_key(&k, |e| e.0) else {
                return false;
            };
            let (_, first, last) = spans[pos];
            if last > after_idx {
                if last <= limit || (first > after_idx && first <= limit) {
                    return true;
                }
                *unc = true;
            }
            false
        };
        let (sym, has_callees) = {
            let memo = self.mention_memo.borrow();
            let Some(&sym) = memo.sym_to_id.get(name) else {
                return Some(false);
            };
            let bm = memo.blocks[b].as_ref().unwrap();
            if check_span(&bm.idents, sym, &mut uncertain) {
                return Some(true);
            }
            (sym, !bm.callees.is_empty())
        };
        if has_callees && self.prepare_reach_for_sym(sym, name) {
            let memo = self.mention_memo.borrow();
            let bm = memo.blocks[b].as_ref().unwrap();
            if memo.reach_by_name[&sym]
                .iter()
                .any(|&csym| check_span(&bm.callees, csym, &mut uncertain))
            {
                return Some(true);
            }
        }
        if uncertain { None } else { Some(false) }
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
            let next = self.mention_memo.borrow().blocks[bp.block]
                .as_ref()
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
        match &self.ast.nodes[n].kind {
            NodeKind::VarDecl { .. } => self.check_var_decl(n, false),
            NodeKind::Assign { .. } => self.check_assign(n),
            NodeKind::IncDec { .. } => self.check_inc_dec(n),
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
