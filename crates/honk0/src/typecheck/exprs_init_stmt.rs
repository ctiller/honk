use std::collections::{HashMap, HashSet};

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
        let mut mutated = false;
        let mut truncated = false;
        for i in 0..stmts.len() {
            if !self.reachable {
                stmts.truncate(i);
                mutated = true;
                truncated = true;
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
            memo.nodes.remove(&b);
            if truncated {
                for bp in &self.blockpos {
                    memo.nodes.remove(&bp.block);
                }
                for sc in &self.scopes {
                    if let Some(node) = sc.node {
                        memo.nodes.remove(&node);
                    }
                }
                for pe in &self.cur.nodepath {
                    memo.nodes.remove(&pe.node);
                }
                if !self.frames.is_empty()
                    && let Some(sf) = self.frames.last().unwrap().sf
                    && self.ast.functions[sf].body == Some(b)
                {
                    memo.reach_version = 0;
                    memo.reach_by_name.clear();
                }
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
            for &(_, sf) in &self.localfns[len..] {
                let name = &self.ast.functions[sf].name;
                if let Some(v) = self.nested_by_name.get_mut(name) {
                    v.pop();
                }
            }
            self.localfns.truncate(len);
            self.localfns_version.set(self.localfns_version.get() + 1);
        }
    }

    /// Memoized per node `n`: collects all identifiers and callees in `n` once,
    /// then checks `name` directly and through any in-scope nested functions
    /// whose bodies transitively mention `name`.
    pub fn mentions_name(&self, n: NodeId, name: &str, _seen: &mut HashSet<FnId>) -> bool {
        if self.node_mentions_direct(n, name) {
            return true;
        }
        if self.localfns.is_empty() || !self.node_has_callees(n) {
            return false;
        }
        self.ensure_reach_for_name(name);
        let memo = self.mention_memo.borrow();
        let Some(reaching) = memo.reach_by_name.get(name) else {
            return false;
        };
        if reaching.is_empty() {
            return false;
        }
        let m = &memo.nodes[&n];
        for c in &m.callees {
            if let Some(sfs) = self.nested_by_name.get(c.as_str()) {
                for &(_, _, sf) in sfs {
                    if reaching.contains(&sf) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn ensure_reach_for_name(&self, name: &str) {
        let ver = self.localfns_version.get();
        let need_rebuild = {
            let memo = self.mention_memo.borrow();
            if memo.reach_version == ver && memo.reach_by_name.contains_key(name) {
                return;
            }
            memo.reach_version != ver
        };
        if need_rebuild {
            for &(_, sf) in &self.localfns {
                if let Some(body) = self.ast.functions[sf].body {
                    self.ensure_node_mentions(body);
                }
            }
            let mut memo = self.mention_memo.borrow_mut();
            memo.reach_version = ver;
            memo.callers_of.clear();
            memo.ident_fns.clear();
            memo.reach_by_name.clear();
            let mut callers_of: HashMap<String, Vec<FnId>> = HashMap::new();
            let mut ident_fns: HashMap<String, Vec<FnId>> = HashMap::new();
            for &(_, sf) in &self.localfns {
                let f = &self.ast.functions[sf];
                if !f.is_nested {
                    continue;
                }
                let Some(body) = f.body else {
                    continue;
                };
                let bm = &memo.nodes[&body];
                for id in &bm.idents {
                    if !f.params.iter().any(|p| p.name == *id) {
                        ident_fns.entry(id.clone()).or_default().push(sf);
                    }
                }
                for c in &bm.callees {
                    if self.nested_by_name.contains_key(c.as_str()) {
                        callers_of.entry(c.clone()).or_default().push(sf);
                    }
                }
            }
            memo.callers_of = callers_of;
            memo.ident_fns = ident_fns;
        }
        let mut memo = self.mention_memo.borrow_mut();
        if memo.reach_by_name.contains_key(name) {
            return;
        }
        let mut reaching: HashSet<FnId> = HashSet::new();
        let mut work: Vec<FnId> = Vec::new();
        if let Some(seeds) = memo.ident_fns.get(name) {
            for &sf in seeds {
                if reaching.insert(sf) {
                    work.push(sf);
                }
            }
        }
        while let Some(callee_sf) = work.pop() {
            let cname = self.ast.functions[callee_sf].name.as_str();
            if let Some(callers) = memo.callers_of.get(cname) {
                for &caller_sf in callers {
                    if !reaching.contains(&caller_sf)
                        && !self.ast.functions[caller_sf]
                            .params
                            .iter()
                            .any(|p| p.name == name)
                    {
                        reaching.insert(caller_sf);
                        work.push(caller_sf);
                    }
                }
            }
        }
        memo.reach_by_name.insert(name.to_string(), reaching);
    }

    fn ensure_node_mentions(&self, n: NodeId) {
        if self.mention_memo.borrow().nodes.contains_key(&n) {
            return;
        }
        let mut m = NodeMentions::default();
        let mut seen = HashSet::new();
        self.collect_mentions_in(n, &mut seen, &mut m);
        self.mention_memo.borrow_mut().nodes.entry(n).or_insert(m);
    }

    fn node_mentions_direct(&self, n: NodeId, name: &str) -> bool {
        self.ensure_node_mentions(n);
        self.mention_memo.borrow().nodes[&n].idents.contains(name)
    }

    fn node_has_callees(&self, n: NodeId) -> bool {
        self.ensure_node_mentions(n);
        !self.mention_memo.borrow().nodes[&n].callees.is_empty()
    }

    fn collect_mentions_in(&self, n: NodeId, seen: &mut HashSet<FnId>, out: &mut NodeMentions) {
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { name: id_name, .. } => {
                if !out.idents.contains(id_name.as_str()) {
                    out.idents.insert(id_name.clone());
                }
            }
            NodeKind::FnDecl(sf) => {
                let sf = *sf;
                if let Some(body) = self.ast.functions[sf].body
                    && seen.insert(sf)
                {
                    self.collect_mentions_in(body, seen, out);
                }
            }
            NodeKind::Call { callee, .. } => {
                let cname = match &self.ast.nodes[*callee].kind {
                    NodeKind::Ident { name, .. } | NodeKind::Dot { name, .. } => {
                        Some(name.as_str())
                    }
                    _ => None,
                };
                if let Some(c) = cname
                    && !out.callees.contains(c)
                {
                    out.callees.insert(c.to_string());
                }
            }
            _ => {}
        }
        children(self.ast, n, |ch| self.collect_mentions_in(ch, seen, out));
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
                if let Some(c) = cname
                    && let Some(sfs) = tc.nested_by_name.get(&c).cloned()
                {
                    for (_, _, sf) in sfs {
                        if seen.contains(&sf) {
                            continue;
                        }
                        let f = &tc.ast.functions[sf];
                        if f.is_nested && !f.params.iter().any(|p| p.name == v_name) {
                            seen.insert(sf);
                            if let Some(body) = f.body
                                && tc.mentions_name(body, v_name, seen)
                            {
                                return true;
                            }
                        }
                    }
                }
            }
            let ch_list = {
                let mut list = Vec::new();
                children(tc.ast, n, |ch| list.push(ch));
                list
            };
            let mut any = false;
            for ch in ch_list {
                if exposes(tc, ch, v_name, field_type, seen) {
                    any = true;
                }
            }
            any
        }
        let v_name = self.ast.vardefs[v].name.clone();
        let mut exposed = false;
        let mut seen = HashSet::new();
        self.later_operands(|this, n, fi| {
            if !exposed && this.names_frame(fi, vframe) {
                let mut s = seen.clone();
                if this.mentions_name(n, &v_name, &mut s) {
                    exposed = exposes(this, n, &v_name, &field_type, &mut seen);
                }
            }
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
