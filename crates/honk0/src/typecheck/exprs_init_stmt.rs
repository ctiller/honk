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
        for i in 0..stmts.len() {
            if !self.reachable {
                stmts.truncate(i);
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
                *t = None;
            }
        }
        if let Some(bp) = self.blockpos.last_mut() {
            bp.idx = stmts.len();
        }
    }

    /// Whether `n` names `name`: an identifier of that name, or a nested
    /// function `n` declares or calls (one that can see the caller's
    /// variable) whose body does.
    pub fn truncate_localfns(&mut self, len: usize) {
        if len < self.localfns.len() {
            self.localfns.truncate(len);
            self.localfns_version.set(self.localfns_version.get() + 1);
        }
    }

    /// Memoized by (node, name) while the functions in scope stay the same:
    /// `seen` only skips nested functions already found not to name `name`,
    /// so a fresh walk gives the same answer.
    pub fn mentions_name(&self, n: NodeId, name: &str, seen: &mut HashSet<FnId>) -> bool {
        let version = self.localfns_version.get();
        {
            let mut memo = self.mention_memo.borrow_mut();
            if memo.0 != version {
                memo.0 = version;
                memo.1.clear();
            }
            if let Some(&b) = memo.1.get(&(n, name.to_string())) {
                return b;
            }
        }
        let _ = seen;
        let b = self.mentions_name_fresh(n, name);
        self.mention_memo
            .borrow_mut()
            .1
            .insert((n, name.to_string()), b);
        b
    }

    fn mentions_name_fresh(&self, n: NodeId, name: &str) -> bool {
        let mut seen = HashSet::new();
        // The nested functions in scope by name, looked up per call below.
        let mut nested: std::collections::HashMap<&str, Vec<FnId>> = Default::default();
        for &(_, sf) in &self.localfns {
            let f = &self.ast.functions[sf];
            if f.is_nested && !f.params.iter().any(|p| p.name == name) {
                nested.entry(f.name.as_str()).or_default().push(sf);
            }
        }
        self.mentions_name_in(n, name, &mut seen, &nested)
    }

    fn mentions_name_in(
        &self,
        n: NodeId,
        name: &str,
        seen: &mut HashSet<FnId>,
        nested: &std::collections::HashMap<&str, Vec<FnId>>,
    ) -> bool {
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { name: id_name, .. } if id_name == name => return true,
            NodeKind::FnDecl(sf) => {
                let sf = *sf;
                if let Some(body) = self.ast.functions[sf].body
                    && seen.insert(sf)
                    && self.mentions_name_in(body, name, seen, nested)
                {
                    return true;
                }
            }
            NodeKind::Call { callee, .. } => {
                // Only a nested function can name the caller's variable, and
                // not under a parameter of that name.
                let cname = match &self.ast.nodes[*callee].kind {
                    NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => {
                        Some(name.as_str())
                    }
                    _ => None,
                };
                if let Some(fs) = cname.and_then(|c| nested.get(c)) {
                    for &sf in fs {
                        if let Some(body) = self.ast.functions[sf].body
                            && seen.insert(sf)
                            && self.mentions_name_in(body, name, seen, nested)
                        {
                            return true;
                        }
                    }
                }
            }
            _ => {}
        }
        let mut hit = false;
        children(self.ast, n, |ch| {
            hit = hit || self.mentions_name_in(ch, name, seen, nested)
        });
        hit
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
            hit = hit || (Some(ch) != body && self.escaping_continue(ch))
        });
        hit
    }

    pub fn exposed_later(&mut self, v: VarDefId) -> bool {
        let v_depth = self.depth(Some(v));
        let vframe = self.frame_of_scope((v_depth - 1).max(0) as usize);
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
                let mut ft = None;
                for (k, f) in tc.ast.structs[st].fields.iter().enumerate() {
                    if f.name == *name_i && k < tc.ast.structinsts[inst].ftypes.len() {
                        ft = tc.ast.structinsts[inst].ftypes[k];
                        break;
                    }
                }
                t = ft?;
            }
            Some(t)
        };
        fn exposes(
            tc: &mut TypeCheck,
            n: NodeId,
            v_name: &str,
            field_type: &dyn Fn(&mut TypeCheck, NodeId) -> Option<TypeId>,
        ) -> bool {
            let mut seen = HashSet::new();
            if n == 0 || !tc.mentions_name(n, v_name, &mut seen) {
                return false;
            }
            if let Some(ft) = field_type(tc, n) {
                return tc.holds_plain_ref(ft);
            }
            if matches!(tc.ast.nodes[n].kind, NodeKind::Ident { .. }) {
                return true;
            }
            let mut in_child = false;
            let mut any = false;
            let ch_list = {
                let mut list = Vec::new();
                children(tc.ast, n, |ch| list.push(ch));
                list
            };
            for ch in ch_list {
                let mut s = HashSet::new();
                if tc.mentions_name(ch, v_name, &mut s) {
                    in_child = true;
                    any = any || exposes(tc, ch, v_name, field_type);
                }
            }
            any || !in_child
        }
        let v_name = self.ast.vardefs[v].name.clone();
        let mut exposed = false;
        self.later_operands(|this, n, fi| {
            exposed =
                exposed || (this.names_frame(fi, vframe) && exposes(this, n, &v_name, &field_type));
        });
        exposed
    }

    /// Whether a function lexically between frame `fi` and `target` has a
    /// parameter `name`, so that `name` in `fi` is not `target`'s.
    pub fn shadowed_between(&self, mut fi: usize, target: usize, name: &str) -> bool {
        while fi != target {
            let shadows = self.frames[fi]
                .sf
                .is_some_and(|sf| self.ast.functions[sf].params.iter().any(|p| p.name == name));
            if shadows {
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

        let mut cut = self.scopes.len();
        let mut exitat = usize::MAX;
        if !self.blockpos.is_empty() {
            let bp = *self.blockpos.last().unwrap();
            let stmts = match &self.ast.nodes[bp.block].kind {
                NodeKind::Block { stmts, .. } => stmts.clone(),
                _ => Vec::new(),
            };
            let frameidx = self.frames.len() - 1;
            if bp.scopeidx == self.scopes.len() - 1
                && self.frame_of_scope(bp.scopeidx) == frameidx
                && bp.idx < stmts.len()
                && !self.escaping_continue(stmts[bp.idx])
            {
                for i in bp.idx + 1..=stmts.len() {
                    let s = if i < stmts.len() {
                        Some(stmts[i])
                    } else {
                        match self.ast.nodes[bp.block].kind {
                            NodeKind::Block { tail, .. } => tail,
                            _ => None,
                        }
                    };
                    let Some(s_node) = s else { break };
                    if self.escaping_continue(s_node) {
                        break;
                    }
                    let to = if matches!(self.ast.nodes[s_node].kind, NodeKind::Return { .. }) {
                        Some(self.frames[frameidx].scopebase)
                    } else if matches!(self.ast.nodes[s_node].kind, NodeKind::Break(_)) {
                        self.find_break_scope(false)
                    } else {
                        None
                    };
                    if let Some(target_scope) = to {
                        cut = target_scope;
                        exitat = i;
                        break;
                    }
                }
            }
        }
        for i in 0..self.scopes.len().min(cut) {
            if self.scopes[i].kind != ScopeKind::Loop {
                continue;
            }
            if let Some(node) = self.scopes[i].node {
                if let NodeKind::ForLoop { .. } = self.ast.nodes[node].kind
                    && (self.ast.nodes[node].vdef == Some(v)
                        || self.ast.nodes[node].idx_def == Some(v))
                {
                    return true;
                }
                if v_depth <= i as i32 && mentions(self, node, self.frame_of_scope(i), &mut seen) {
                    return true;
                }
            }
        }
        let blockpos_len = self.blockpos.len();
        for k in 0..blockpos_len {
            let bp = self.blockpos[k];
            if (bp.scopeidx as i32) < v_depth - 1 {
                continue;
            }
            let fi = self.frame_of_scope(bp.scopeidx);
            let fr = &self.frames[fi];
            if fr.isfunval
                && !fr.isdefault
                && bp.scopeidx == fr.scopebase
                && v_depth - 1 < bp.scopeidx as i32
                && mentions(self, bp.block, fi, &mut seen)
            {
                return true;
            }
            let (stmts, tail) = match &self.ast.nodes[bp.block].kind {
                NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
                _ => (Vec::new(), None),
            };
            let exits = k + 1 == blockpos_len && exitat != usize::MAX;
            if bp.scopeidx >= cut && !exits {
                continue;
            }
            let end = if exits {
                (exitat + 1).min(stmts.len())
            } else {
                stmts.len()
            };
            if bp.idx + 1 < end {
                for &stmt in &stmts[bp.idx + 1..end] {
                    if mentions(self, stmt, fi, &mut seen) {
                        return true;
                    }
                }
            }
            if (!exits || exitat == stmts.len())
                && bp.idx < stmts.len()
                && let Some(t) = tail
                && mentions(self, t, fi, &mut seen)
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
