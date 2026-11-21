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
                excl_use: false,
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
        excl_use: bool,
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
            excl_use,
            arr,
        });
    }

    pub fn check_grows_since(&mut self, base: usize, built: &Roots, what: &str, t: Option<TypeId>) {
        self.check_grows_since_kind(base, built, what, t, false);
    }

    pub fn check_receiver_shrinks_since(
        &mut self,
        base: usize,
        receiver: &Roots,
        what: &str,
        t: Option<TypeId>,
    ) {
        self.check_grows_since_kind(base, receiver, what, t, true);
    }

    fn check_grows_since_kind(
        &mut self,
        base: usize,
        built: &Roots,
        what: &str,
        t: Option<TypeId>,
        shrinks_only: bool,
    ) {
        let arr = t.and_then(|tid| self.sole_resizable_in(tid));
        let log_len = self.cur.growlog.len();
        for i in base..log_len {
            let e = self.cur.growlog[i].clone();
            if shrinks_only && !e.excl_use {
                continue;
            }
            if arr.is_some() && e.arr.is_some() && !self.top_const_eq(arr.unwrap(), e.arr.unwrap())
            {
                continue;
            }
            for b in &built.alts {
                let may = self.may_alias_roots(e.root, e.exact, b.root, b.exact);
                if may == Alias::No || self.grows_through_capture(e.at, b.root) {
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
                // A shrink of a push's or append's receiver is §9.6's
                // receiver conflict (§5.1 rule 2, §1.3).
                if e.shrink
                    && may == Alias::Yes
                    && let Some((at, rmsg)) = self.receiver_conflict(&e, what)
                {
                    self.error_line(at, rmsg);
                }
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
        if rec.grow_params.is_empty() && rec.grow_externals.is_empty() {
            return;
        }
        let grow_params = rec.grow_params.clone();
        let grow_externals = rec.grow_externals.clone();
        for (pi, arrs) in &grow_params {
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
        for (vd, arrs) in &grow_externals {
            for arr in arrs {
                let mapped = self.map_class(spec, *vd, argvals);
                let vd_name = &self.var_display(*vd);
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
        let mut paths = Vec::new();
        let pending = self.named_paths_outside(spec, &mut paths);
        // Shrink checking needs a conservative projection of each captured
        // holder, including every component of a root owner.
        self.seen_pass = self.seen_pass.wrapping_add(1);
        if self.seen_pass == 0 {
            self.seen_stamp.iter_mut().for_each(|s| *s = 0);
            self.seen_pass = 1;
        }
        let pass = self.seen_pass;
        for (v, _) in paths {
            for x in std::iter::once(v).chain(self.ast.vardefs[v].components.iter().copied()) {
                if x >= self.seen_stamp.len() {
                    self.seen_stamp.resize(self.ast.vardefs.len().max(x + 1), 0);
                }
                if self.seen_stamp[x] != pass {
                    self.seen_stamp[x] = pass;
                    out.push(x);
                }
            }
        }
        pending
    }

    // Preserve typed field paths for construction checks; None denotes a
    // conservative whole-variable use while a specialization is pending.
    pub fn named_paths_outside(
        &mut self,
        spec: FnSpecId,
        out: &mut Vec<(VarDefId, Option<NodeId>)>,
    ) -> bool {
        if let Some(cached) = self.namedoutside.get(&spec) {
            out.clone_from(cached);
            return false;
        }
        let mut walked = super::state::FxSet::default();
        let mut named = Vec::new();
        let mut pending = false;
        let mut to_visit = vec![spec];
        while let Some(sp) = to_visit.pop() {
            if self.ast.functions[self.ast.fnspecs[sp].sf].is_extern || !walked.insert(sp) {
                continue;
            }
            if sp != spec
                && !self.ast.functions[self.ast.fnspecs[sp].sf].is_nested
                && !self.ast.fnspecs[sp].is_fun_val
                && let Some(cached) = self.namedoutside.get(&sp)
            {
                named.extend_from_slice(cached);
                continue;
            }
            if self.record_of(sp).is_none() {
                pending = true;
                continue;
            }
            let rounds = self.ast.fnspecs[sp].rounds;
            let cached_uses = self
                .specuses
                .get(&sp)
                .is_some_and(|uses| uses.rounds == rounds);
            if !cached_uses {
                let mut sp_vars = Vec::new();
                let mut sp_callees = Vec::new();
                if let Some(body) = self.ast.fnspecs[sp].body {
                    let mut v_seen = HashSet::new();
                    let mut c_seen = HashSet::new();
                    self.each_use(
                        body,
                        &mut |tc, v, node| {
                            let vd = &tc.ast.vardefs[v];
                            if (vd.is_global || vd.owner_spec != Some(sp))
                                && v_seen.insert((v, node))
                            {
                                sp_vars.push((v, Some(node)));
                            }
                        },
                        &mut |_tc, callee, _call, _args| {
                            if c_seen.insert(callee) {
                                sp_callees.push(callee);
                            }
                        },
                    );
                }
                self.specuses.insert(
                    sp,
                    SpecializationUses {
                        rounds,
                        paths: sp_vars,
                        callees: sp_callees,
                    },
                );
            }
            let uses = &self.specuses[&sp];
            named.extend_from_slice(&uses.paths);
            for &c_sp in &uses.callees {
                if !walked.contains(&c_sp) {
                    to_visit.push(c_sp);
                }
            }
        }

        let mut seen = HashSet::new();
        let mut add = |v, path, out_vec: &mut Vec<_>| {
            if seen.insert((v, path)) {
                out_vec.push((v, path));
            }
        };

        for &(v, path) in &named {
            let is_global = self.ast.vardefs[v].is_global;
            let outside_owner = self.ast.vardefs[v]
                .owner_spec
                .is_none_or(|os| !walked.contains(&os));
            if is_global || outside_owner {
                add(v, path, out);
            }
        }

        if pending {
            let globals = self.ast.globals.clone();
            for g in globals {
                if matches!(&self.ast.nodes[g].kind, NodeKind::VarDecl { .. }) {
                    for &gd in &self.ast.nodes[g].defs {
                        add(gd, None, out);
                    }
                }
            }
            for vd in self.vars.clone() {
                add(vd, None, out);
            }
        } else {
            self.namedoutside.insert(spec, out.clone());
        }
        pending
    }

    /// Inside a nested function, two variables it captures are disjoint
    /// when one is taken exclusively (§9.6, §9.7): judged at its call.
    pub fn captures_apart(&self, v: VarDefId, b: VarDefId) -> bool {
        let f = self.cur_real_frame();
        let (Some(sf), Some(spec)) = (f.sf, f.spec) else {
            return false;
        };
        let outside = |x: VarDefId| {
            let d = &self.ast.vardefs[x];
            !d.is_global && d.ty.is_some() && d.owner_spec.is_some() && d.owner_spec != Some(spec)
        };
        v != b && self.ast.functions[sf].is_nested && outside(v) && outside(b)
    }

    /// A growth in a nested function's call, made through what it captures
    /// other than the built variable `b`, which its body does not name.
    fn grows_through_capture(&self, at: NodeId, b: Option<VarDefId>) -> bool {
        let Some(b) = b else { return false };
        let f = self.cur_real_frame();
        let (Some(sf), Some(spec)) = (f.sf, f.spec) else {
            return false;
        };
        let d = &self.ast.vardefs[b];
        if !self.ast.functions[sf].is_nested || d.is_global || d.owner_spec == Some(spec) {
            return false;
        }
        let NodeKind::Call { callee, .. } = &self.ast.nodes[at].kind else {
            return false;
        };
        let NodeKind::Ident { name, .. } = &self.ast.nodes[*callee].kind else {
            return false;
        };
        let bname = d.name.clone();
        self.ast.functions.iter().any(|g| {
            g.is_nested
                && g.name == *name
                && g.body.is_some_and(|body| !mentions(self.ast, body, &bname))
        })
    }

    /// The receiver conflict a shrink event `e` makes with the push or
    /// append whose value `what` names, and where it is reported.
    fn receiver_conflict(&self, e: &GrowEvent, what: &str) -> Option<(crate::diag::Line, String)> {
        let (method, recv) = if let Some(r) = what.strip_prefix("the element pushed into ") {
            ("push", r)
        } else if let Some(r) = what.strip_prefix("the element allocated in ") {
            ("resize", r)
        } else {
            ("append", what.strip_prefix("the run appended to ")?)
        };
        let tail = format!("the receiver of {method}, borrowed until the call (§9.6)");
        let at_node = &self.ast.nodes[e.at];
        if let Some(rest) = e.what.strip_prefix("call ")
            && let Some((callee, _)) = rest.split_once(", which ")
            && let NodeKind::Call { args, .. } = &at_node.kind
        {
            // Lent `excl` at the call, or shrunk by what the callee captures.
            for &a in args {
                let lent = self.lent(a);
                if let Some(x) = self.ast.nodes[a].excl_at.or(self.ast.nodes[lent].excl_at)
                    && matches!(&self.ast.nodes[lent].kind, NodeKind::Ident { name, .. } if name == recv)
                {
                    return Some((x, format!("cannot lend {recv} exclusively: it is {tail}")));
                }
            }
            let l = self.callee_name_at(e.at);
            return Some((
                l,
                format!("cannot call {callee}: it shrinks {recv}, {tail}"),
            ));
        }
        // A direct shrink, at its receiver.
        let mut l = at_node.line;
        if let NodeKind::Call { callee, .. } = &at_node.kind
            && let NodeKind::Dot { obj, .. } = &self.ast.nodes[*callee].kind
        {
            l = self.ast.nodes[*obj].line;
        }
        Some((l, format!("cannot {}: it is {tail}", e.what)))
    }
}

fn mentions(ast: &Ast, n: NodeId, x: &str) -> bool {
    if matches!(&ast.nodes[n].kind, NodeKind::Ident { name, .. } if name == x) {
        return true;
    }
    let mut found = false;
    crate::clone::children(ast, n, |c| found |= mentions(ast, c, x));
    found
}

impl TypeCheck<'_> {
    /// The call that is the excl use of variable `v` a nested function `sf`
    /// shrinks at `call`: when called from a nested function that does not
    /// own or name `v` either, the outermost such call, made where the
    /// variable is (§5.1, §7.5).
    pub fn outermost_nested_call(
        &self,
        v: VarDefId,
        mut sf: FnId,
        mut call: NodeId,
    ) -> (FnId, NodeId) {
        let vname = &self.ast.vardefs[v].name;
        for fi in (0..self.frames.len() - 1).rev() {
            let (g, outer) = (&self.frames[fi + 1], &self.frames[fi]);
            let (Some(osf), Some(ocall)) = (outer.sf, outer.call) else {
                break;
            };
            let of = &self.ast.functions[osf];
            if g.isfunval
                || outer.isfunval
                || !of.is_nested
                || self.depth(Some(v)) > outer.scopebase as i32
                || self.is_region_fn(Some(osf))
                || of.qname.starts_with("__honk_op_")
                || of
                    .body
                    .is_some_and(|b| self.mentions_name(b, vname, &mut Default::default()))
            {
                break;
            }
            (sf, call) = (osf, ocall);
        }
        (sf, call)
    }
}
