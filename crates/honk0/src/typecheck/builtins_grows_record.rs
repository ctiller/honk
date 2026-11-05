use std::collections::HashSet;

use super::state::*;
use crate::ast::*;

struct CalleeGrowthCall<'a> {
    at: NodeId,
    spec: FnSpecId,
    argvals: &'a [Val],
    name: &'a str,
}

impl<'a> TypeCheck<'a> {
    pub fn note_grow(&mut self, at: NodeId, roots: &Roots, what: &str, t: Option<TypeId>) {
        let arr = t.and_then(|tid| self.sole_resizable_in(tid));
        for a in &roots.alts {
            let Some(root) = a.root else { continue };
            if self.is_temp(Some(root)) {
                continue;
            }
            self.cur.growlog.push(GrowEvent {
                at,
                root: Some(root),
                exact: a.exact,
                what: what.to_string(),
                shrink: false,
                arr,
            });
            self.note_root_event(
                root,
                |tc, s, i| {
                    let n_entries = tc.ast.fnspecs[s].record.grow_params.len();
                    for idx in 0..n_entries {
                        if tc.ast.fnspecs[s].record.grow_params[idx].0 == i {
                            let existing = tc.ast.fnspecs[s].record.grow_params[idx].1.clone();
                            let already = existing.iter().any(|&u| match (u, arr) {
                                (Some(ut), Some(at)) => tc.type_eq(ut, at),
                                (None, None) => true,
                                _ => false,
                            });
                            if !already {
                                tc.ast.fnspecs[s].record.grow_params[idx].1.push(arr);
                            }
                            return;
                        }
                    }
                    tc.ast.fnspecs[s].record.grow_params.push((i, vec![arr]));
                },
                |tc, s| {
                    let n_entries = tc.ast.fnspecs[s].record.grow_externals.len();
                    for idx in 0..n_entries {
                        if tc.ast.fnspecs[s].record.grow_externals[idx].0 == root {
                            let existing = tc.ast.fnspecs[s].record.grow_externals[idx].1.clone();
                            let already = existing.iter().any(|&u| match (u, arr) {
                                (Some(ut), Some(at)) => tc.type_eq(ut, at),
                                (None, None) => true,
                                _ => false,
                            });
                            if !already {
                                tc.ast.fnspecs[s].record.grow_externals[idx].1.push(arr);
                            }
                            return;
                        }
                    }
                    tc.ast.fnspecs[s]
                        .record
                        .grow_externals
                        .push((root, vec![arr]));
                },
            );
        }
    }

    pub fn note_shrink_event(
        &mut self,
        at: NodeId,
        root: VarDefId,
        bound: Option<TypeId>,
        what: &str,
        t: Option<TypeId>,
    ) {
        if self.is_temp(Some(root)) {
            return;
        }
        let arr = t.and_then(|tid| self.sole_resizable_in(tid));
        self.cur.growlog.push(GrowEvent {
            at,
            root: Some(root),
            exact: bound.is_none(),
            what: what.to_string(),
            shrink: true,
            arr,
        });
    }

    pub fn check_grows_since(&mut self, base: usize, built: &Roots, what: &str, t: Option<TypeId>) {
        let arr = t.and_then(|tid| self.sole_resizable_in(tid));
        let log_len = self.cur.growlog.len();
        for i in base..log_len {
            let e = self.cur.growlog[i].clone();
            if arr.is_some() && e.arr.is_some() && !self.top_const_eq(arr.unwrap(), e.arr.unwrap())
            {
                continue;
            }
            for b in &built.alts {
                let may = self.may_alias_roots(e.root, e.exact, b.root, b.exact);
                if may == Alias::No {
                    continue;
                }
                let reason = if e.shrink {
                    "shrink would free the storage it is built in"
                } else {
                    "growth would land inside it"
                };
                let msg = format!(
                    "cannot {}: {what} is still under construction, and the {reason} (§1.3)",
                    e.what
                );
                if may == Alias::Yes {
                    self.error(e.at, msg.clone());
                }
                if let (Some(grown), Some(built_vd)) = (e.root, b.root) {
                    self.growconflicts.push(GrowConflict {
                        at: e.at,
                        spec: self.cur_real_frame().spec,
                        grown,
                        built: built_vd,
                        msg,
                    });
                }
            }
        }
    }

    pub fn apply_callee_grows(&mut self, at: NodeId, spec: FnSpecId, argvals: &[Val], name: &str) {
        let is_extern = self.ast.functions[self.ast.fnspecs[spec].sf].is_extern;
        let n_types = self.ast.fnspecs[spec].arg_types.len();

        if is_extern {
            for i in 0..n_types {
                let pt = self.ast.fnspecs[spec].arg_types[i];
                if is_plain_ref(&self.ast.types[pt])
                    && let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind
                    && self.class_of(sub) == SizeClass::Resizable
                {
                    self.note_callee_growth(
                        CalleeGrowthCall {
                            at,
                            spec,
                            argvals,
                            name,
                        },
                        i,
                        "may grow",
                        Some(sub),
                    );
                }
            }
            return;
        }

        let Some(rec) = self.record_of(spec) else {
            return;
        };
        for (pi, arrs) in &rec.grow_params {
            for arr in arrs {
                self.note_callee_growth(
                    CalleeGrowthCall {
                        at,
                        spec,
                        argvals,
                        name,
                    },
                    *pi as usize,
                    "grows",
                    *arr,
                );
            }
        }
        for (vd, arrs) in &rec.grow_externals {
            for arr in arrs {
                let mapped = self.map_class(spec, *vd, argvals);
                let vd_name = &self.ast.vardefs[*vd].name;
                self.note_grow(
                    at,
                    &mapped,
                    &format!("call {name}, which grows {vd_name}"),
                    *arr,
                );
            }
        }
    }

    fn note_callee_growth(
        &mut self,
        call: CalleeGrowthCall<'_>,
        mut i: usize,
        how: &str,
        arr: Option<TypeId>,
    ) {
        let CalleeGrowthCall {
            at,
            spec,
            argvals,
            name,
        } = call;
        let n_params = self.ast.fnspecs[spec].params.len();
        let view = i >= n_params;
        if view {
            i -= n_params;
        }
        if i >= argvals.len() {
            return;
        }
        let roots = if view {
            argvals[i].held.roots.clone()
        } else {
            let pt = self.ast.fnspecs[spec].arg_types[i];
            self.class_arg_roots(pt, &argvals[i])
        };
        let Some(root) = roots.root(&self.ast.vardefs) else {
            return;
        };
        if self.is_temp(Some(root)) {
            return;
        }
        let root_name = &self.ast.vardefs[root].name;
        self.note_grow(
            at,
            &roots,
            &format!("call {name}, which {how} {root_name}"),
            arr,
        );
    }

    pub fn named_outside(&mut self, spec: FnSpecId, out: &mut Vec<VarDefId>) -> bool {
        if let Some(cached) = self.namedoutside.get(&spec) {
            out.clone_from(cached);
            return false;
        }
        let mut walked = HashSet::new();
        let mut named = Vec::new();
        let mut pending = false;
        let mut to_visit = vec![spec];
        while let Some(sp) = to_visit.pop() {
            if self.ast.functions[self.ast.fnspecs[sp].sf].is_extern || !walked.insert(sp) {
                continue;
            }
            if self.record_of(sp).is_none() {
                pending = true;
                continue;
            }
            if let Some(body) = self.ast.fnspecs[sp].body {
                self.each_use(
                    body,
                    &mut |_tc, v, _node| named.push(v),
                    &mut |_tc, callee, _call, _args| to_visit.push(callee),
                );
            }
        }

        let mut seen = HashSet::new();
        let mut add = |tc: &Self, v: VarDefId, out_vec: &mut Vec<VarDefId>| {
            if seen.insert(v) {
                out_vec.push(v);
            }
            for &c in &tc.ast.vardefs[v].components {
                if seen.insert(c) {
                    out_vec.push(c);
                }
            }
        };

        for &v in &named {
            let is_global = self.ast.vardefs[v].is_global;
            let outside_owner = self.ast.vardefs[v]
                .owner_spec
                .is_none_or(|os| !walked.contains(&os));
            if is_global || outside_owner {
                add(self, v, out);
            }
        }

        if pending {
            let globals = self.ast.globals.clone();
            for g in globals {
                if matches!(&self.ast.nodes[g].kind, NodeKind::VarDecl { .. }) {
                    for &gd in &self.ast.nodes[g].defs {
                        add(self, gd, out);
                    }
                }
            }
            for vd in self.vars.clone() {
                add(self, vd, out);
            }
        } else {
            self.namedoutside.insert(spec, out.clone());
        }
        pending
    }
}
