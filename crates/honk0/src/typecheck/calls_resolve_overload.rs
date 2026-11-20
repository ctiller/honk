use crate::ast::*;

use super::diag_subst::is_branch_construct;
use super::state::*;

impl<'a> TypeCheck<'a> {
    /// Whether the default of `sf`'s parameter `param` is being written out
    /// around this call already.
    pub(super) fn default_in_place(&mut self, sf: FnId, param: usize) -> bool {
        let mut found = false;
        self.each_default_in_place(|_, fr| {
            found |= fr.defaultfn == Some(sf) && fr.defaultparam == param as isize;
        });
        found
    }

    /// A default that recurs (§7.1, §7.8): the call to the function returning
    /// its value, in place of writing it out again. A generic function's
    /// takes the type arguments this call binds (`bindings`).
    pub(super) fn recurring_default(
        &mut self,
        c: NodeId,
        sf: FnId,
        param: usize,
        bindings: &[(String, TypeId)],
    ) -> NodeId {
        let tyargs: Option<Vec<TypeId>> = self.ast.functions[sf]
            .generics
            .iter()
            .map(|g| bindings.iter().find(|(n, _)| *n == g.name).map(|&(_, t)| t))
            .collect();
        let (Some(&th), Some(tyargs)) = (self.ast.surface.default_thunks.get(&(sf, param)), tyargs)
        else {
            let pname = &self.ast.functions[sf].params[param].name;
            let qname = &self.ast.functions[sf].qname;
            self.error(c, format!("the default of parameter {pname} of {qname} leads to this call, which takes it again (§7.1)"));
        };
        let p_def = self.ast.functions[sf].params[param].default_val.unwrap();
        let line = self.ast.nodes[p_def].line;
        let (name, ns) = (
            self.ast.functions[th].name.clone(),
            self.ast.functions[th].ns.clone(),
        );
        let callee = self.ast.new_node(NodeKind::Ident { name, ns }, line);
        let call = NodeKind::Call {
            callee,
            tyargs,
            args: Vec::new(),
            trailing: None,
        };
        self.ast.new_node(call, line)
    }

    /// Candidate functions and their lexical environments have matching positions.
    pub fn resolve_call(
        &mut self,
        c: NodeId,
        cands_env: (&[FnId], &[Option<FnSpecId>]),
        name: &str,
        pre: (Option<&mut Val>, &mut Option<NodeId>),
        entry_nomatch: (bool, Option<&mut bool>),
        expected: Option<TypeId>,
    ) -> Val {
        let (cands, envs) = cands_env;
        let (preval, prenode) = pre;
        let (entryreach, mut nomatch) = entry_nomatch;

        // A missing required argument is known before evaluating any argument.
        // Report it at the call, ahead of errors inside its supplied arguments.
        if let [sf] = cands {
            let params = &self.ast.functions[*sf].params;
            let required = params
                .iter()
                .position(|p| p.default_val.is_some())
                .unwrap_or(params.len());
            let given = match &self.ast.nodes[c].kind {
                NodeKind::Call { args, .. } => args.len() + usize::from(prenode.is_some()),
                _ => unreachable!(),
            };
            if given < required {
                if let Some(nm) = &mut nomatch {
                    **nm = true;
                    return Val::default();
                }
                let at_least = if required < params.len() {
                    "at least "
                } else {
                    ""
                };
                self.error(c, format!("wrong number of arguments: too few arguments: {given} given, {at_least}{required} needed"));
            }
        }

        let mut argnodes = Vec::new();
        let mut argvals = Vec::new();
        if let Some(pn) = prenode {
            let mut v = preval.unwrap().clone();
            let mut pn_node = *pn;
            self.ref_arg(&mut pn_node, &mut v);
            *pn = pn_node;
            self.ast.nodes[pn_node].expr_type = v.ty;
            argnodes.push(pn_node);
            argvals.push(v);
        }
        // A call its caller rechecks as an argument (recheck_args) takes the
        // arguments it discovered when the caller discovered it: discovering
        // them again at each level of nesting doubled the work per level.
        let redo = self.redo == Some(c);
        if redo {
            self.redo = None;
        }
        let key = (cands.to_vec(), envs.to_vec(), argnodes.len());
        if let Some(d) = self.discovered.get(&c).filter(|d| redo && d.key == key) {
            argnodes.extend_from_slice(&d.nodes);
            argvals.extend_from_slice(&d.vals);
            self.reachable &= d.reach;
        } else {
            let found = self.discover_args(c, (cands, envs), argnodes.len(), &mut nomatch);
            let Some((nodes, vals)) = found else {
                return Val::default();
            };
            argnodes.extend_from_slice(&nodes);
            argvals.extend_from_slice(&vals);
            let reach = self.reachable;
            self.discovered.insert(
                c,
                Discovered {
                    key,
                    nodes,
                    vals,
                    reach,
                },
            );
        }
        self.finish_call(
            c,
            (cands, envs),
            name,
            (prenode, entryreach, nomatch),
            (argnodes, argvals),
            expected,
        )
    }

    /// The arguments of call `c` checked before its overload is chosen, with
    /// `off` arguments (a receiver) before them; None when one is an array
    /// whose element type is still pending and `nomatch` takes that.
    fn discover_args(
        &mut self,
        c: NodeId,
        cands_env: (&[FnId], &[Option<FnSpecId>]),
        off: usize,
        nomatch: &mut Option<&mut bool>,
    ) -> Option<(Vec<NodeId>, Vec<Val>)> {
        let (cands, envs) = cands_env;
        let (mut argnodes, mut argvals) = (Vec::new(), Vec::new());
        let c_args = match &self.ast.nodes[c].kind {
            NodeKind::Call { args, .. } => args.clone(),
            _ => Vec::new(),
        };
        if let Some(pe) = self.cur.nodepath.last_mut()
            && pe.node == c
        {
            pe.discovering = true;
        }
        // A resolved parameter supplies context to calls and branch constructs:
        // generic defaults and branch shapes use that destination (§7.1, §6.4).
        let single = if cands.len() == 1 {
            Some(cands[0])
        } else {
            None
        };
        for (i, a) in c_args.into_iter().enumerate() {
            let branch = nomatch.is_none() && is_branch_construct(self.ast, a);
            let want = single
                .filter(|_| branch || matches!(self.ast.nodes[a].kind, NodeKind::Call { .. }))
                .and_then(|f| self.ast.functions[f].params.get(i + off).and_then(|p| p.ty))
                .map(|pt| self.subst_env(pt, envs[0]))
                .filter(|&pt| !branch || !matches!(self.ast.types[pt].kind, TypeKind::Ref { .. }))
                .map(|pt| {
                    if branch {
                        pt
                    } else {
                        self.ast.types[pt].ref_sub().unwrap_or(pt)
                    }
                })
                .filter(|&pt| !self.has_generics(pt));
            let saved_argpath = self.argpath;
            self.argpath = Some(a);
            let mut v = self.check_v(a, want);
            self.argpath = saved_argpath;
            if nomatch.is_some() && self.is_pending_array(v.ty) {
                if let Some(nm) = nomatch {
                    **nm = true;
                }
                if let Some(pe) = self.cur.nodepath.last_mut()
                    && pe.node == c
                {
                    pe.discovering = false;
                }
                return None;
            }
            let a_line = self.ast.nodes[a].line;
            self.require_complete(v.ty.unwrap(), a_line);
            let mut a_node = a;
            self.ref_arg(&mut a_node, &mut v);
            argnodes.push(a_node);
            self.ast.nodes[a_node].expr_type = v.ty;
            argvals.push(v);
        }
        if let Some(pe) = self.cur.nodepath.last_mut()
            && pe.node == c
        {
            pe.discovering = false;
        }
        Some((argnodes, argvals))
    }

    /// A value, no storage, passed to a plain `T&` parameter of a call's one
    /// candidate, its type otherwise the parameter's: a reference binds an
    /// lvalue (language §3.8), reported at the argument.
    fn unnamed_storage_arg(&mut self, cands: &[FnId], argnodes: &[NodeId], argvals: &[Val]) {
        let [sf] = cands else { return };
        for (i, (&a, v)) in argnodes.iter().zip(argvals).enumerate() {
            let Some(pt) = self.ast.functions[*sf].params.get(i).and_then(|p| p.ty) else {
                continue;
            };
            let TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } = self.ast.types[pt].kind
            else {
                continue;
            };
            let value = !(v.lvalue || v.storagebranches || v.isnull || v.emptyarr || v.hasslot)
                && !matches!(self.ast.nodes[a].kind, NodeKind::Call { .. });
            let Some(t) = v.ty.filter(|_| value) else {
                continue;
            };
            if self.ast.types[pt].cq
                || self.ast.types[sub].cq
                || t == self.fntype
                || is_ref_or_slice(&self.ast.types[t])
                || self.has_generics(sub)
                || !self.top_const_eq(t, sub)
            {
                continue;
            }
            self.error(a, "a mutable reference argument must name storage");
        }
    }

    /// The rest of resolve_call, once the arguments are discovered.
    fn finish_call(
        &mut self,
        c: NodeId,
        cands_env: (&[FnId], &[Option<FnSpecId>]),
        name: &str,
        pre_nomatch: (&mut Option<NodeId>, bool, Option<&mut bool>),
        args: (Vec<NodeId>, Vec<Val>),
        expected: Option<TypeId>,
    ) -> Val {
        let (cands, envs) = cands_env;
        let (prenode, entryreach, mut nomatch) = pre_nomatch;
        let (mut argnodes, mut argvals) = args;
        for &sf in cands {
            if self.ast.functions[sf].broken_sig {
                self.abandon();
            }
        }

        let mut best = MatchInfo::default();
        let (mut tied, mut converting) = (Vec::new(), Vec::new());
        let mut failures = String::new();
        self.match_candidates(
            c,
            (cands, envs),
            &mut argvals,
            (&mut tied, &mut converting),
            Some(&mut failures),
            name,
        );
        if !tied.is_empty() {
            best = tied[0].clone();
        }

        let ambiguous = |tc: &mut Self, set: &[MatchInfo]| -> ! {
            let mut which = String::new();
            for mi in set {
                let sf = mi.sf.unwrap();
                let where_str = tc.where_line(tc.ast.functions[sf].line);
                which.push_str(&format!("\n  candidate {name} at {where_str}"));
                for i in mi.nwritten..tc.ast.functions[sf].params.len() {
                    let pname = &tc.ast.functions[sf].params[i].name;
                    let extra = if i == mi.nwritten {
                        format!(", taking the default of {pname}")
                    } else {
                        format!(", {pname}")
                    };
                    which.push_str(&extra);
                }
            }
            tc.error(
                c,
                format!("ambiguous call to {name}: multiple overloads match equally well{which}"),
            )
        };

        if tied.len() > 1 {
            ambiguous(self, &tied);
        }
        if tied.is_empty() {
            let v = self.try_dispatch(
                c,
                cands,
                envs,
                (&mut argnodes, &mut argvals),
                name,
                entryreach,
            );
            if v.ty.is_some() {
                return v;
            }
            if let Some(nm) = &mut nomatch {
                **nm = true;
                return Val::default();
            }
            if converting.is_empty() {
                for av in &argvals {
                    self.no_array_join(av);
                }
                if self.ast.structs.iter().any(|s| s.unknown) {
                    for &sf in cands {
                        for p in &self.ast.functions[sf].params {
                            if let Some(pty) = p.ty
                                && self.mentions_unknown(pty)
                            {
                                self.abandon();
                            }
                        }
                    }
                }
                self.unnamed_storage_arg(cands, &argnodes, &argvals);
                if let [sf] = cands {
                    for (i, p) in self.ast.functions[*sf].params.clone().iter().enumerate() {
                        if let Some(t) = p.ty
                            && let Some(v) = argvals.get(i)
                        {
                            let t = self.subst_env(t, envs[0]);
                            if !self.has_generics(t) && !self.mentions_unknown(t) {
                                self.check_pool_transfer(v.ty, t, argnodes[i]);
                            }
                        }
                    }
                }
                self.error(
                    c,
                    format!("no matching overload for call to {name}{failures}"),
                );
            }
            if converting.len() > 1 {
                ambiguous(self, &converting);
            }
            best = converting[0].clone();
        }

        let nm_is_some = nomatch.is_some();
        self.judge_call_casts(cands, &best, &argnodes, &argvals, |tc, trial| {
            let (mut ties, mut conv) = (Vec::new(), Vec::new());
            tc.match_candidates(c, (cands, envs), trial, (&mut ties, &mut conv), None, name);
            if ties.len() == 1 {
                return tc.same_match(&ties[0], &best);
            }
            let adt = trial.iter().any(|av| {
                let t = av.ty.map(|ty| {
                    if tc.is_plain_ref(ty) {
                        tc.ast.types[ty].ref_sub().unwrap_or(ty)
                    } else {
                        ty
                    }
                });
                matches!(
                    t.map(|tid| &tc.ast.types[tid].kind),
                    Some(TypeKind::Enum { .. })
                )
            });
            ties.is_empty()
                && conv.len() == 1
                && !nm_is_some
                && !adt
                && tc.same_match(&conv[0], &best)
        });

        self.contextual_float_call(
            c,
            (cands, envs),
            (&argnodes, &mut argvals),
            &mut best,
            expected,
            name,
        );

        let mut denv = None;
        if best.nwritten < best.paramtypes.len() {
            denv = self.param_default_env(&best);
            self.add_param_defaults(
                c,
                &mut best,
                &mut argnodes,
                &mut argvals,
                prenode.is_some(),
                denv,
            );
        }
        self.load_slice_args(&mut argvals, &best.paramtypes);
        let cline = self.ast.nodes[c].line;
        self.ref_slice_args(&mut argvals, &best.paramtypes, cline);

        {
            let saved_r = self.reachable;
            self.reachable = entryreach;
            self.bind_branches_by_ref(
                &mut argnodes,
                &mut argvals,
                &best.paramtypes,
                best.sf.unwrap(),
                -1,
                best.nwritten,
            );
            self.reachable = saved_r;
        }

        self.check_excl_lends(c, &argnodes, &argvals, &best.paramtypes);
        self.check_lend_markers(c, &argnodes, &best.paramtypes);
        self.check_lend_rights(&argnodes, &best.paramtypes, best.sf);
        let opt_nodes: Vec<Option<NodeId>> = argnodes.iter().map(|&n| Some(n)).collect();
        let spec = self.get_or_create_spec(&best, &mut argvals, c, &opt_nodes);
        self.apply_callee_shrinks(c, spec, &argvals, name, &opt_nodes);
        self.apply_callee_grows(c, spec, &argvals, name);

        let argsreach = self.reachable;
        self.reachable = entryreach;
        self.recheck_args(c, (cands, denv), &mut best, &mut argnodes, -1, |_| {});

        let best_sf = best.sf.unwrap();
        if self.ast.functions[best_sf].is_extern {
            let limit = best.paramtypes.len().min(argvals.len());
            for i in 0..limit {
                let pt = best.paramtypes[i];
                if !self.ast.types[pt].is_ref_or_slice()
                    || self.ast.types[pt].cq
                    || argvals[i].prov.writable
                {
                    continue;
                }
                let (pname, pt_str) = (
                    &self.ast.functions[best_sf].params[i].name,
                    self.type_str(pt),
                );
                self.error(argnodes[i], format!("extern fn {name}: parameter {pname} of type {pt_str} takes a writable value; a read-only one needs the parameter declared const (§9.5)"));
            }
        }

        self.set_arg_nodes(c, &argnodes);
        if let Some(ci) = &mut self.ast.nodes[c].call_info {
            ci.spec = Some(spec);
        } else {
            self.ast.nodes[c].call_info = Some(Box::new(CallInfo {
                spec: Some(spec),
                ..Default::default()
            }));
        }

        self.check_callee_relative(c, spec, &argvals);
        self.callees_return(c, &[spec], argsreach);
        self.call_result(c, spec, &mut argvals)
    }

    pub fn recheck_args<F: FnMut(&mut Self)>(
        &mut self,
        c: NodeId,
        cands_denv: (&[FnId], Option<FnSpecId>),
        mi: &mut MatchInfo,
        argnodes: &mut [NodeId],
        skip: isize,
        mut atskip: F,
    ) {
        let (cands, denv) = cands_denv;
        let saved_curdst = std::mem::take(&mut self.curdst);
        let sf = mi.sf.expect("MatchInfo must have a function");
        let (paramtypes, nwritten) = (mi.paramtypes.clone(), mi.nwritten);

        for i in 0..paramtypes.len() {
            if i as isize == skip {
                atskip(self);
                self.set_arg_node(c, i, argnodes[i]);
                continue;
            }
            self.unref_for_value_param(&mut argnodes[i], paramtypes[i]);
            let p_type = self.ast.functions[sf].params[i].ty;
            if i < nwritten
                && self.user_ref_of(argnodes[i])
                && cands.len() == 1
                && let Some(pt) = p_type
                && !self.has_generics(pt)
                && matches!(self.ast.types[pt].kind, TypeKind::Ref { .. })
            {
                let sub = self.ast.types[pt].ref_sub().unwrap();
                let loaded = self.load_type(sub);
                if self.class_of(loaded) == SizeClass::Fixed {
                    let child = match &self.ast.nodes[argnodes[i]].kind {
                        NodeKind::Unary { expr, .. } => *expr,
                        _ => argnodes[i],
                    };
                    let s = self.expr_str(child);
                    self.warn(
                        argnodes[i],
                        format!("redundant &: {s} is passed by reference without it (§4.1)"),
                    );
                }
            }
            if i < nwritten {
                let mut node = argnodes[i];
                self.redo = Some(node);
                self.check_arg(&mut node, Some(paramtypes[i]));
                self.redo = None;
                argnodes[i] = node;
            } else {
                let mut node = argnodes[i];
                let pt = paramtypes[i];
                self.in_param_default(c, mi, denv, i, |tc| {
                    tc.check_arg(&mut node, Some(pt));
                });
                argnodes[i] = node;
            }
            if self.class_of(paramtypes[i]) != SizeClass::Fixed {
                self.ast.nodes[argnodes[i]].nf_temp = true;
            }
            self.set_arg_node(c, i, argnodes[i]);
        }
        self.curdst = saved_curdst;
    }

    pub fn callees_return(&mut self, c: NodeId, specs: &[FnSpecId], argsreach: bool) {
        // A callee may end any catch region around the call (effects §3.3).
        if argsreach && self.catch.frames > 0 && !specs.iter().all(|&sp| self.catch_machinery(sp)) {
            self.note_fail(super::calls_spec_env::FailKind::Any);
        }
        let mut mayreturn = false;
        for &sp in specs {
            let sf = self.ast.fnspecs[sp].sf;
            self.checkfree_callee(c, sf);
            self.apply_callee_rebinds(sp);
            let rec = self.record_of(sp);
            // A capability member's handler is assumed to resume unless the
            // member's `ensures` is `false` (§7.3).
            let resumes = self
                .ast
                .surface
                .resuming_ops
                .contains(&self.ast.functions[sf].name);
            mayreturn = mayreturn || rec.is_none() || rec.unwrap().may_return || resumes;
        }
        self.reachable = self.reachable && argsreach && mayreturn;
    }

    pub fn bind_branches_by_ref(
        &mut self,
        argnodes: &mut [NodeId],
        argvals: &mut [Val],
        paramtypes: &[TypeId],
        sf: FnId,
        skip: isize,
        end: usize,
    ) {
        let limit = paramtypes.len().min(argvals.len()).min(end);
        for i in 0..limit {
            if i as isize != skip {
                let decl = self.ast.functions[sf].params[i].ty;
                let (mut n, mut v) = (argnodes[i], argvals[i].clone());
                self.bind_branch_by_ref(&mut n, &mut v, paramtypes[i], decl);
                argnodes[i] = n;
                argvals[i] = v;
            }
        }
    }

    pub fn bind_branch_by_ref(
        &mut self,
        n: &mut NodeId,
        v: &mut Val,
        pt: TypeId,
        declared: Option<TypeId>,
    ) {
        let is_slice =
            declared.is_some_and(|d| matches!(self.ast.types[d].kind, TypeKind::Slice { .. }));
        if !is_slice {
            self.no_array_join(v);
        }
        let byref = v.storagebranches
            && matches!(
                self.ast.types[pt].kind,
                TypeKind::Ref {
                    len_storage: None,
                    ..
                }
            );
        if !byref {
            self.ref_copy_warnings(v);
        }
        if !byref && !self.viewed_whole(*n, v, pt) {
            return;
        }
        let saved_curdst = std::mem::take(&mut self.curdst);
        let saved_constslot = std::mem::replace(&mut self.constslot, false);
        let saved_quiet = std::mem::replace(&mut self.quiet, true);

        *v = self.check_value(n, Some(pt), true, false, false);

        self.curdst = saved_curdst;
        self.constslot = saved_constslot;
        self.quiet = saved_quiet;
    }
}
