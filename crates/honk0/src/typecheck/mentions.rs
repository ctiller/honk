use std::collections::HashSet;

use crate::ast::*;
use crate::clone::walk::children;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub(super) fn clear_node_memo(memo: &mut MentionCache, n: NodeId) {
        if n < memo.nodes.len() {
            memo.nodes[n] = None;
        }
        if n < memo.blocks.len() {
            memo.blocks[n] = None;
        }
        memo.used_after_cache.clear();
    }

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

    /// Whether `n` names `name`: an identifier of that name, or a nested
    /// function `n` calls (one that can see the caller's variable) whose
    /// body does (§5.1). Declaring a body does not run it (§9.8): a nested
    /// function `n` declares counts only when named after its declaration.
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

    pub(super) fn prepare_reach_for_sym(&self, sym: u32, name: &str) -> bool {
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

    pub(super) fn sync_localfns_index(&self) {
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

    pub(super) fn ensure_reach_for_sym(&self, sym: u32, name: &str) {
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

    pub(super) fn ensure_node_mentions(&self, n: NodeId) {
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

    pub(super) fn visit_mentions_in(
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
            NodeKind::FnDecl(sf) if self.decl_named_later(*sf) && seen.insert(*sf) => {
                if let Some(body) = self.ast.functions[*sf].body {
                    self.ensure_node_mentions(body);
                    let memo = self.mention_memo.borrow();
                    let bm = memo.nodes[body].as_ref().unwrap();
                    let captured = |id| {
                        !self.ast.functions[*sf]
                            .params
                            .iter()
                            .any(|p| memo.sym_to_id.get(&p.name) == Some(&id))
                    };
                    bm.idents
                        .iter()
                        .copied()
                        .filter(|&id| captured(id))
                        .for_each(&mut *on_ident);
                    bm.callees
                        .iter()
                        .copied()
                        .filter(|&id| captured(id))
                        .for_each(&mut *on_callee);
                }
            }
            NodeKind::Call { callee, .. } => {
                if let NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } =
                    &self.ast.nodes[*callee].kind
                {
                    if name == "\u{1f}assume" {
                        return;
                    }
                    on_callee(self.mention_memo.borrow_mut().intern(name));
                }
            }
            _ => {}
        }
        children(self.ast, n, |ch| {
            self.visit_mentions_in(ch, seen, on_ident, on_callee)
        });
    }

    /// Records, for each nested function `stmts` declares, whether a later
    /// statement or `tail` names it: only then may its body run (§9.8).
    fn note_decls_named_later(&self, stmts: &[NodeId], tail: Option<NodeId>) {
        let mut later: HashSet<u32> = HashSet::new();
        for &item in tail.iter().chain(stmts.iter().rev()) {
            if let NodeKind::FnDecl(sf) = self.ast.nodes[item].kind {
                let sym = self
                    .mention_memo
                    .borrow_mut()
                    .intern(&self.ast.functions[sf].name);
                let named = later.contains(&sym);
                self.mention_memo.borrow_mut().decl_named.insert(sf, named);
            }
            self.ensure_node_mentions(item);
            let memo = self.mention_memo.borrow();
            let m = memo.nodes[item].as_ref().unwrap();
            later.extend(m.idents.iter().chain(m.callees.iter()).copied());
        }
    }

    /// Whether nested function `sf`'s declaration counts as naming what its
    /// body names; when its block is not yet summarized, it does.
    pub(super) fn decl_named_later(&self, sf: FnId) -> bool {
        self.mention_memo
            .borrow()
            .decl_named
            .get(&sf)
            .copied()
            .unwrap_or(true)
    }

    pub(super) fn ensure_block_mentions(&self, b: NodeId) {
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
            self.note_decls_named_later(stmts, *tail);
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

    pub(super) fn block_mentions_in_range(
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
}
