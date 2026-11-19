use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn ultimate_root(&self, mut v: Option<VarDefId>) -> Option<VarDefId> {
        while let Some(cur) = v {
            if let Some(parent) = self.ast.vardefs[cur].class_from {
                v = Some(parent);
            } else {
                break;
            }
        }
        v
    }

    /// Whether a call passes some pool parameter of in-progress `spec` an
    /// exactly rooted argument whose storage is not the one the cycle's
    /// entry passed there (§7.8).
    pub fn pool_args_moved(&self, spec: FnSpecId, argvals: &[Val]) -> bool {
        let params = &self.ast.fnspecs[spec].params;
        params.iter().zip(argvals).any(|(&p, a)| {
            let Some(pr) = self.ast.vardefs[p].ref_prov.root(&self.ast.vardefs) else {
                return false;
            };
            self.ast.vardefs[pr].pool_class
                && !a.none()
                && a.exact()
                && self.ultimate_root(Some(pr)) != self.ultimate_root(a.root(&self.ast.vardefs))
        })
    }

    pub fn validate_pool_args(&mut self, spec: FnSpecId, argvals: &[Val], callnode: NodeId) {
        self.validate_component_pool_args(spec, argvals, callnode);
        let params = self.ast.fnspecs[spec].params.clone();
        for (i, &p) in params.iter().enumerate() {
            if i >= argvals.len() {
                break;
            }
            let pr = self.ast.vardefs[p].ref_prov.root(&self.ast.vardefs);
            let Some(pr) = pr else {
                continue;
            };
            if argvals[i].none() {
                continue;
            }
            let pools = self.ast.vardefs[pr].class_pools.clone();
            let actual = self.pools_of(argvals[i].root(&self.ast.vardefs));
            for cp in pools {
                if !argvals[i].exact() || !actual.contains(&cp) {
                    let p_name = &self.ast.vardefs[p].name;
                    let cp_name = &self.ast.vardefs[cp].name;
                    self.error(callnode, format!("recursive call passes {p_name} rooted outside {cp_name}, which the cycle's entry call rooted there (§3.9)"));
                }
            }
            if !self.ast.vardefs[pr].pool_class {
                continue;
            }
            if !argvals[i].exact()
                || self.ultimate_root(Some(pr))
                    != self.ultimate_root(argvals[i].root(&self.ast.vardefs))
            {
                let p_name = &self.ast.vardefs[p].name;
                self.error(callnode, format!("recursive call passes {p_name} rooted differently from the cycle's entry call; this parameter must keep the same storage throughout the cycle (§7.8)"));
            }
        }
    }

    pub fn validate_thread_args(&mut self, spec: FnSpecId, argvals: &[Val], callnode: NodeId) {
        let params = self.ast.fnspecs[spec].params.clone();
        for (i, &p) in params.iter().enumerate() {
            if i >= argvals.len() {
                break;
            }
            let pr = self.ast.vardefs[p].ref_prov.root(&self.ast.vardefs);
            let Some(pr) = pr else {
                continue;
            };
            if self.threadedclasses.get(&pr).is_none_or(|tc| tc.broken) {
                continue;
            }
            if argvals[i].none() {
                continue;
            }
            let ar = argvals[i].root(&self.ast.vardefs);
            let is_bounded = self.threadedclasses.get(&pr).is_some_and(|tc| tc.bounded);
            let rooted =
                argvals[i].exact() || (is_bounded && argvals[i].prov.roots.alts.len() == 1);
            if !rooted
                || self.ultimate_root(Some(pr)) != self.ultimate_root(ar)
                || !self.threaded_chain(ar)
            {
                let call_line = self.ast.nodes[callnode].line;
                let p_name = &self.ast.vardefs[p].name;
                let sf = self.ast.fnspecs[spec].sf;
                let sf_name = &self.ast.functions[sf].name;
                let in_prog = self.ast.fnspecs[spec].in_progress;
                let prefix = if in_prog {
                    "the recursive call at "
                } else {
                    "the call at "
                };
                let suffix = if in_prog {
                    "the cycle's entry call".to_string()
                } else {
                    format!("the first call of {sf_name}")
                };
                let where_str = self.where_line(call_line);
                let why =
                    format!("{prefix}{where_str} passes {p_name} rooted differently from {suffix}");
                self.unthread(pr, &why);
                continue;
            }
            if ar == Some(pr) {
                continue;
            }
            if let Some(ar_vd) = ar
                && let Some(at) = self.threadedclasses.get_mut(&ar_vd)
                && !at.heirs.contains(&pr)
            {
                at.heirs.push(pr);
            }
        }
    }

    pub fn threaded_chain(&self, r: Option<VarDefId>) -> bool {
        let Some(vd) = r else {
            return true;
        };
        if self.ast.vardefs[vd].class_from.is_none() || self.ast.vardefs[vd].pool_class {
            return true;
        }
        if let Some(tc) = self.threadedclasses.get(&vd) {
            return !tc.broken && !tc.bounded;
        }
        false
    }

    pub fn note_threaded_class(&mut self, cls: VarDefId) {
        let from = self.ast.vardefs[cls].class_from;
        let parent_info = if let Some(f) = from {
            if self.ast.vardefs[f].class_from.is_some() && !self.ast.vardefs[f].pool_class {
                let Some(parent) = self.threadedclasses.get(&f) else {
                    return;
                };
                Some((f, parent.bounded, parent.broken, parent.why.clone()))
            } else {
                None
            }
        } else {
            None
        };
        self.threadedclasses.entry(cls).or_default();
        let Some((parent_id, bounded, broken, why)) = parent_info else {
            return;
        };
        if let Some(tc) = self.threadedclasses.get_mut(&cls) {
            tc.bounded = bounded;
            if broken {
                tc.broken = true;
                tc.why = why;
            }
        }
        if !broken && let Some(parent) = self.threadedclasses.get_mut(&parent_id) {
            parent.heirs.push(cls);
        }
    }

    pub fn thread_storable(&self, r: Option<VarDefId>) -> bool {
        let Some(vd) = r else {
            return false;
        };
        let Some(tc) = self.threadedclasses.get(&vd) else {
            return false;
        };
        if tc.broken {
            return false;
        }
        let Some(u) = self.ultimate_root(Some(vd)) else {
            return false;
        };
        if self.ast.vardefs[u].is_global {
            return true;
        }
        if let Some(os) = self.ast.vardefs[u].owner_spec {
            let sf = self.ast.fnspecs[os].sf;
            return !self.ast.fnspecs[os].in_cycle && !self.fn_is_rec(sf);
        }
        false
    }

    pub fn unthread(&mut self, cls: VarDefId, why: &str) {
        let heirs = {
            let Some(tc) = self.threadedclasses.get_mut(&cls) else {
                return;
            };
            if tc.broken {
                return;
            }
            tc.broken = true;
            tc.why = why.to_string();
            tc.heirs.clone()
        };
        for h in heirs {
            self.unthread(h, why);
        }
    }

    pub fn cycle_store_error(&self, root: Option<VarDefId>, more: &str) -> String {
        let mut s =
            "references may only be passed down, not stored, inside a recursive cycle (§7.8)"
                .to_string();
        let mut sep = ": ";
        if let Some(vd) = root
            && let Some(tc) = self.threadedclasses.get(&vd)
            && tc.broken
        {
            s.push_str(sep);
            s.push_str(&tc.why);
            sep = "; ";
        }
        if !more.is_empty() {
            s.push_str(sep);
            s.push_str(more);
        }
        s
    }

    pub fn need_on_path<F: FnMut(usize) -> (Option<FnId>, Option<FnSpecId>)>(
        &mut self,
        spec: FnSpecId,
        t: FnSpecId,
        at: NodeId,
        n: isize,
        mut step: F,
    ) {
        let t_sf = self.ast.fnspecs[t].sf;
        let mut found = n - 1;
        while found >= 0 && step(found as usize).0 != Some(t_sf) {
            found -= 1;
        }
        if found < 0 {
            let spec_name = &self.ast.functions[self.ast.fnspecs[spec].sf].name;
            let t_name = &self.ast.functions[t_sf].name;
            self.error(at, format!("call to {spec_name} requires an enclosing call of {t_name} (it does `return ... from {t_name}`)"));
        }
        if step(found as usize).1 != Some(t) {
            self.error(
                at,
                "recursive call changes the enclosing specialization of a long-distance return",
            );
        }
        let mut to_add = Vec::new();
        for i in (found + 1)..n {
            if let Some(sp) = step(i as usize).1 {
                to_add.push(sp);
            }
        }
        for sp in to_add {
            self.add_need(sp, t);
        }
    }

    pub fn validate_needs(&mut self, spec: FnSpecId, callnode: NodeId) {
        let needs = self.ast.fnspecs[spec].needs.clone();
        let n = self.frames.len() as isize;
        for t in needs {
            let frames_info: Vec<(Option<FnId>, Option<FnSpecId>)> = self
                .frames
                .iter()
                .map(|f| (if f.isfunval { None } else { f.sf }, f.spec))
                .collect();
            self.need_on_path(spec, t, callnode, n, |i| frames_info[i]);
        }
    }

    pub fn add_need(&mut self, s: FnSpecId, t: FnSpecId) {
        if s == t || self.ast.fnspecs[s].needs.contains(&t) {
            return;
        }
        self.ast.fnspecs[s].needs.push(t);
        let edges = self.ast.fnspecs[s].need_edges.clone();
        for e in &edges {
            let n = e.1.len() as isize;
            let edge_steps = e.1.clone();
            self.need_on_path(s, t, e.0, n, |i| {
                (Some(edge_steps[i].0), Some(edge_steps[i].1))
            });
        }
    }

    pub fn returned_target(
        &mut self,
        target: Option<FnSpecId>,
        at: usize,
        count: usize,
        rets: &[TypeId],
    ) -> bool {
        let Some(t) = target else {
            return false;
        };
        if !self.ast.fnspecs[t].rets_known {
            return false;
        }
        let target_rets = self.ast.fnspecs[t].rets.clone();
        if count == 1 && rets.len() > 1 {
            // Forwarding more or fewer values than the function returns is
            // the return's own error (§7.1), reported there.
            if target_rets.len() != rets.len() {
                return true;
            }
            for r in 0..rets.len() {
                if !self.type_eq(rets[r], target_rets[r]) {
                    return false;
                }
            }
            return true;
        }
        rets.len() == 1 && at < target_rets.len() && self.type_eq(rets[0], target_rets[at])
    }
}
