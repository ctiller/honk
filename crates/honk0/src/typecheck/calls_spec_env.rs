use std::collections::HashSet;

use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn narrowed_optionals(&self, mi: &MatchInfo) -> Vec<VarDefId> {
        let mut out = Vec::new();
        let mut seenvars = HashSet::new();
        let mut seenenvs = HashSet::new();

        let optional = |tc: &Self, v: VarDefId| -> bool {
            let vd = &tc.ast.vardefs[v];
            if vd.narrowed.is_none() {
                return false;
            }
            let Some(ty) = vd.ty else {
                return false;
            };
            matches!(tc.ast.types[ty].kind, TypeKind::Ref { optional: true, .. })
        };

        for &v in &self.narrowedglobals {
            if optional(self, v) && seenvars.insert(v) {
                out.push(v);
            }
        }

        fn addenv(
            tc: &TypeCheck<'_>,
            e: Option<FnSpecId>,
            mut fi: isize,
            out: &mut Vec<VarDefId>,
            seenvars: &mut HashSet<VarDefId>,
            seenenvs: &mut HashSet<Option<FnSpecId>>,
        ) {
            if e.is_some() && !seenenvs.insert(e) {
                return;
            }
            while fi >= 0 {
                let fi_u = fi as usize;
                let end = if fi_u + 1 < tc.frames.len() {
                    tc.frames[fi_u + 1].varbase
                } else {
                    tc.vars.len()
                };
                for i in tc.frames[fi_u].varbase..end {
                    let v = tc.vars[i];
                    let vd = &tc.ast.vardefs[v];
                    if vd.narrowed.is_some()
                        && let Some(ty) = vd.ty
                        && matches!(tc.ast.types[ty].kind, TypeKind::Ref { optional: true, .. })
                        && seenvars.insert(v)
                    {
                        out.push(v);
                    }
                }
                fi = tc.frames[fi_u].lexframe;
            }
            let mut sp = e;
            while let Some(s) = sp {
                for (_, fb) in &tc.ast.fnspecs[s].fn_vals {
                    addenv(tc, fb.env, tc.lex_frame_fb(fb), out, seenvars, seenenvs);
                }
                sp = tc.ast.fnspecs[s].lex_parent;
            }
        }

        let fi = self.lex_frame_sf(mi.env, mi.sf.unwrap());
        addenv(self, mi.env, fi, &mut out, &mut seenvars, &mut seenenvs);
        for (_, fb) in &mi.fnvals {
            addenv(
                self,
                fb.env,
                self.lex_frame_fb(fb),
                &mut out,
                &mut seenvars,
                &mut seenenvs,
            );
        }
        out
    }

    pub fn env_read_of(&self, vd: VarDefId) -> EnvRead {
        let v = &self.ast.vardefs[vd];
        EnvRead {
            var: vd,
            assigned: v.assigned,
            maybe_assigned: v.maybe_assigned,
            ref_root_known: v.ref_root_known,
            ref_prov: v.ref_prov.clone(),
            contents: v.contents.clone(),
            content_byte_view: v.content_byte_view,
            slot_ref: v.slot_ref,
        }
    }

    pub fn note_env_read(&mut self, vd: VarDefId) {
        let spec = self.cur_real_frame().spec;
        let Some(spec) = spec else {
            return;
        };
        if self.ast.vardefs[vd].is_global || self.ast.vardefs[vd].owner_spec == Some(spec) {
            return;
        }
        if self.ast.fnspecs[spec].env_reads.iter().any(|r| r.var == vd) {
            return;
        }
        let er = self.env_read_of(vd);
        self.ast.fnspecs[spec].env_reads.push(er);
    }

    pub fn note_callee_env_reads(&mut self, callee: FnSpecId) {
        let spec = self.cur_real_frame().spec;
        let Some(spec) = spec else {
            return;
        };
        if spec == callee {
            return;
        }
        let callee_reads = self.ast.fnspecs[callee].env_reads.clone();
        for r in callee_reads {
            if self.ast.vardefs[r.var].owner_spec == Some(spec) {
                continue;
            }
            let known = self.ast.fnspecs[spec]
                .env_reads
                .iter()
                .any(|s| s.var == r.var);
            if !known {
                self.ast.fnspecs[spec].env_reads.push(r);
            }
        }
    }

    pub fn env_is(&self, vd: VarDefId, r: &EnvRead) -> bool {
        let v = &self.ast.vardefs[vd];
        v.assigned == r.assigned
            && (v.is_var || v.maybe_assigned == r.maybe_assigned)
            && v.ref_root_known == r.ref_root_known
            && v.ref_prov == r.ref_prov
            && v.contents == r.contents
            && v.content_byte_view == r.content_byte_view
            && v.slot_ref == r.slot_ref
    }

    pub fn env_unchanged(&self, spec: FnSpecId) -> bool {
        for r in &self.ast.fnspecs[spec].env_reads {
            if !self.env_is(r.var, r) {
                return false;
            }
        }
        true
    }

    pub fn record_env_exits(&mut self, spec: FnSpecId) {
        self.ast.fnspecs[spec].env_exits.clear();
        let vars: Vec<VarDefId> = self.ast.fnspecs[spec]
            .env_reads
            .iter()
            .map(|r| r.var)
            .collect();
        for v in vars {
            let er = self.env_read_of(v);
            self.ast.fnspecs[spec].env_exits.push(er);
        }
    }

    pub fn replay_env_exits(&mut self, spec: FnSpecId) {
        let exits = self.ast.fnspecs[spec].env_exits.clone();
        for x in exits {
            let v = x.var;
            self.ast.vardefs[v].assigned = x.assigned;
            self.ast.vardefs[v].maybe_assigned =
                self.ast.vardefs[v].maybe_assigned || x.maybe_assigned;
            if self.env_is(v, &x) {
                continue;
            }
            self.ast.vardefs[v].ref_root_known = x.ref_root_known;
            self.ast.vardefs[v].ref_prov = x.ref_prov;
            self.ast.vardefs[v].contents = x.contents;
            self.ast.vardefs[v].content_byte_view = x.content_byte_view;
            self.ast.vardefs[v].slot_ref = self.ast.vardefs[v].slot_ref || x.slot_ref;
            self.note_fact(v, 0);
        }
    }

    pub fn note_exit(&mut self, tf: usize, added: Option<&OuterExit>) {
        if !self.reachable || self.frames[tf].exits.is_none() {
            return;
        }
        // The deferred statements of every scope it leaves run first.
        let undo = self.leave_defers(self.frames[tf].scopebase);
        self.note_exit_now(tf, added);
        for (v, a, m) in undo.into_iter().rev() {
            self.ast.vardefs[v].assigned = a;
            self.ast.vardefs[v].maybe_assigned = m;
        }
    }

    fn note_exit_now(&mut self, tf: usize, added: Option<&OuterExit>) {
        let isassigned = |tc: &Self, v: VarDefId| -> bool {
            tc.ast.vardefs[v].assigned || added.is_some_and(|a| a.assigned.contains(&v))
        };
        let maybe = |tc: &Self, v: VarDefId| -> bool {
            tc.ast.vardefs[v].maybe_assigned || added.is_some_and(|a| a.maybe_assigned.contains(&v))
        };

        let target = self.frames[tf].spec.unwrap();
        let mut e = self.frames[tf].exits.take().unwrap();
        let e_vars = e.vars.clone();
        for i in 0..e.vars.len() {
            let v = e.vars[i];
            e.assigned[i] = (!e.reached || e.assigned[i]) && isassigned(self, v);
            e.maybeassigned[i] = (e.reached && e.maybeassigned[i]) || maybe(self, v);
        }
        e.reached = true;
        self.frames[tf].exits = Some(e);

        for k in (tf + 1)..self.frames.len() {
            let Some(mine) = &self.frames[k].exits else {
                continue;
            };
            let mut x_assigned = Vec::new();
            let mut x_maybe_assigned = Vec::new();
            for &v in &e_vars {
                let Some(at) = mine.vars.iter().position(|&mv| mv == v) else {
                    continue;
                };
                if isassigned(self, v) {
                    x_assigned.push(v);
                }
                if maybe(self, v) && !mine.maybeonentry[at] {
                    x_maybe_assigned.push(v);
                }
            }
            let Some(k_spec) = self.frames[k].spec else {
                continue;
            };
            let mut known = false;
            for o in &mut self.ast.fnspecs[k_spec].outer_exits {
                if o.target != target {
                    continue;
                }
                o.assigned.retain(|v| x_assigned.contains(v));
                for v in x_maybe_assigned.clone() {
                    if !o.maybe_assigned.contains(&v) {
                        o.maybe_assigned.push(v);
                    }
                }
                known = true;
            }
            if !known {
                self.ast.fnspecs[k_spec].outer_exits.push(OuterExit {
                    target,
                    assigned: x_assigned,
                    maybe_assigned: x_maybe_assigned,
                });
            }
        }
    }

    pub fn replay_outer_exits(&mut self, spec: FnSpecId) {
        let outer_exits = self.ast.fnspecs[spec].outer_exits.clone();
        for x in &outer_exits {
            for i in (0..self.frames.len()).rev() {
                if self.frames[i].isfunval || self.frames[i].spec != Some(x.target) {
                    continue;
                }
                self.note_exit(i, Some(x));
                break;
            }
        }
    }

    pub fn share_cycle_env_reads(&mut self, head: FnSpecId) {
        let members = self.ast.fnspecs[head].cycle_members.clone();
        let mut all: Vec<EnvRead> = Vec::new();
        let add = |to: &mut Vec<EnvRead>, r: &EnvRead| {
            if !to.iter().any(|s| s.var == r.var) {
                to.push(r.clone());
            }
        };
        for &m in &members {
            let reads = self.ast.fnspecs[m].env_reads.clone();
            for r in &reads {
                let owner = self.ast.vardefs[r.var].owner_spec;
                if !members.iter().any(|&mem| Some(mem) == owner) {
                    add(&mut all, r);
                }
            }
        }
        for &m in &members {
            for r in &all {
                add(&mut self.ast.fnspecs[m].env_reads, r);
            }
        }
    }

    pub fn apply_callee_rebinds(&mut self, spec: FnSpecId) {
        let rec = self.record_of(spec);
        let Some(rec) = rec else {
            return;
        };
        let rebound = rec.rebound_optionals.clone();
        let caller = self.cur_real_frame().spec;
        for v in rebound {
            self.ast.vardefs[v].narrowed = None;
            if let Some(caller_spec) = caller
                && self.ast.vardefs[v].owner_spec != Some(caller_spec)
                && !self.ast.fnspecs[caller_spec]
                    .record
                    .rebound_optionals
                    .contains(&v)
            {
                self.ast.fnspecs[caller_spec]
                    .record
                    .rebound_optionals
                    .push(v);
            }
        }
    }
}
