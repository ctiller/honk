use super::state::*;
use crate::ast::*;
use crate::diag::Line;

impl<'a> TypeCheck<'a> {
    pub fn try_dispatch(
        &mut self,
        c: NodeId,
        cands: &[FnId],
        envs: &[Option<FnSpecId>],
        args: (&mut [NodeId], &mut [Val]),
        name: &str,
        entryreach: bool,
    ) -> Val {
        let (argnodes, argvals) = args;
        let mut found: isize = -1;
        let mut matches = Vec::new();
        let mut enumtype: Option<TypeId> = None;
        let mut byref = false;

        let adt_at = |tc: &Self, vals: &[Val], pos: usize, isref: &mut bool| -> Option<TypeId> {
            let at = vals[pos].ty?;
            let mut et = None;
            *isref = false;
            if matches!(tc.ast.types[at].kind, TypeKind::Enum { .. }) {
                et = Some(at);
                *isref = vals[pos].storagebranches;
            } else if tc.is_plain_ref(at) {
                let sub = tc.ast.types[at].ref_sub().unwrap();
                if matches!(tc.ast.types[sub].kind, TypeKind::Enum { .. }) {
                    et = Some(sub);
                    *isref = true;
                }
            }
            if let Some(e) = et {
                let varmode = match tc.ast.types[e].kind {
                    TypeKind::Enum { varmode, .. } => varmode,
                    _ => false,
                };
                *isref = *isref && varmode;
            }
            et
        };

        let dispatches = |tc: &mut Self,
                          vals: &mut [Val],
                          pos: usize,
                          et: TypeId,
                          isref: bool,
                          defaults: bool,
                          vm: &mut Vec<MatchInfo>|
         -> bool {
            let n_vars = match &tc.ast.types[et].kind {
                TypeKind::Enum { en, .. } => tc.ast.enums[*en].variants.len(),
                _ => return false,
            };
            for vi in 0..n_vars {
                let cline = tc.ast.nodes[c].line;
                let vt = tc.ast.variant_type_of(et, vi, cline);
                let saved = vals[pos].clone();
                vals[pos].ty = Some(if isref {
                    tc.ast.ref_to(vt, cline, false)
                } else {
                    vt
                });
                let (mut onlymatch, mut onlyconverting) =
                    (MatchInfo::default(), MatchInfo::default());
                let (mut count, mut converting) = (0, 0);
                for (&sf, &env) in cands.iter().zip(envs) {
                    let mut mi = MatchInfo {
                        sf: Some(sf),
                        env,
                        ..Default::default()
                    };
                    let mut why = String::new();
                    if !tc.try_match(sf, c, vals, &mut mi, &mut why, defaults) {
                        continue;
                    }
                    if mi.tier == MatchInfo::INTTOFLOAT {
                        onlyconverting = mi;
                        converting += 1;
                    } else {
                        onlymatch = mi;
                        count += 1;
                    }
                }
                vals[pos] = saved;
                if count == 0 {
                    count = converting;
                    onlymatch = onlyconverting;
                }
                if count != 1 {
                    return false;
                }
                vm.push(onlymatch);
            }
            true
        };

        let mut withdefaults = false;
        for pos in 0..argvals.len() {
            let mut isref = false;
            let et = adt_at(self, argvals, pos, &mut isref);
            let Some(et) = et else {
                continue;
            };
            let mut vm = Vec::new();
            if !dispatches(self, argvals, pos, et, isref, false, &mut vm) {
                let mut unused = Vec::new();
                withdefaults =
                    withdefaults || dispatches(self, argvals, pos, et, isref, true, &mut unused);
                continue;
            }
            if found >= 0 {
                self.error(c, format!("call to {name} could dispatch on more than one argument (v1 allows a single dispatch position)"));
            }
            found = pos as isize;
            matches = vm;
            enumtype = Some(et);
            byref = isref;
        }

        if found < 0 {
            if withdefaults {
                self.error(c, format!("call to {name} dispatches on a variant only with every argument written: a dispatched call passes no case's defaults (§8.2)"));
            }
            return Val::default();
        }

        let found_u = found as usize;
        let et = enumtype.unwrap();

        self.judge_call_casts(cands, &matches[0], argnodes, argvals, |tc, trial| {
            let (mut ties, mut conv) = (Vec::new(), Vec::new());
            tc.match_candidates(c, (cands, envs), trial, (&mut ties, &mut conv), None, name);
            if !ties.is_empty() {
                return false;
            }
            let mut alike = false;
            for pos in 0..trial.len() {
                let mut isref = false;
                let et_trial = adt_at(tc, trial, pos, &mut isref);
                let mut vm = Vec::new();
                let Some(et_trial) = et_trial else {
                    continue;
                };
                if !dispatches(tc, trial, pos, et_trial, isref, false, &mut vm) {
                    continue;
                }
                if pos as isize != found {
                    return false;
                }
                alike = true;
                for vi in 0..vm.len() {
                    alike = alike && tc.same_match(&vm[vi], &matches[vi]);
                }
            }
            alike
        });

        let (en, varmode) = match &self.ast.types[et].kind {
            TypeKind::Enum { en, varmode, .. } => (*en, *varmode),
            _ => unreachable!(),
        };
        let n_vars = self.ast.enums[en].variants.len();
        for (vi, m) in matches.iter().enumerate().take(n_vars) {
            let cline = self.ast.nodes[c].line;
            let vt = self.ast.variant_type_of(et, vi, cline);
            if matches!(
                self.ast.types[m.paramtypes[found_u]].kind,
                TypeKind::Ref { .. }
            ) {
                if !varmode {
                    let en_name = &self.ast.enums[en].name;
                    let vt_str = self.type_str(vt);
                    self.error(c, format!("cannot pass the payload of fixed-mode {en_name} by reference to a case of {name} (§3.5); take it by value: {vt_str}"));
                }
                // A whole assignment may replace a resizable ADT's variant
                // while the case runs (§3.5, §8.2).
                if self.class_of(et) == SizeClass::Resizable {
                    let en_name = &self.ast.enums[en].name;
                    let vt_str = self.type_str(vt);
                    self.error(c, format!("cannot pass the payload of resizable {en_name} by reference to a case of {name} (§3.5, §8.2); take it by value: {vt_str}"));
                }
            } else if self.has_rel_ref_t(vt, false) {
                let var_name = &self.ast.enums[en].variants[vi].name;
                let vt_str = self.type_str(vt);
                self.error(c, format!("cannot copy the payload of {var_name}, which contains self-relative references, into a case of {name} taking it by value (§3.9); take it by reference: {vt_str}&"));
            }
        }

        if byref && !self.is_plain_ref(argvals[found_u].ty.unwrap()) {
            let saved_r = self.reachable;
            self.reachable = entryreach;
            let saved_curdst = std::mem::take(&mut self.curdst);
            let saved_constslot = std::mem::replace(&mut self.constslot, false);
            let cline = self.ast.nodes[c].line;
            let ref_et = self.ast.ref_to(et, cline, false);
            argvals[found_u] =
                self.check_value(&mut argnodes[found_u], Some(ref_et), true, false, false);
            self.curdst = saved_curdst;
            self.constslot = saved_constslot;
            self.reachable = saved_r;
        }

        if let Some(ic) = argvals[found_u].implicitcopy {
            self.implicit_copy_error(ic);
        }
        self.ref_copy_warnings(&argvals[found_u]);

        {
            let saved_r = self.reachable;
            self.reachable = entryreach;
            self.bind_branches_by_ref(
                argnodes,
                argvals,
                &matches[0].paramtypes,
                matches[0].sf.unwrap(),
                found,
                usize::MAX,
            );
            self.reachable = saved_r;
        }

        if let Some(ci) = &mut self.ast.nodes[c].call_info {
            ci.dispatch_arg = found as i32;
        }
        self.load_slice_args(argvals, &matches[0].paramtypes);
        let cline = self.ast.nodes[c].line;
        self.ref_slice_args(argvals, &matches[0].paramtypes, cline);
        // The call lends its arguments once, before tag selection, as its
        // cases declare them (§8.2, §9.6).
        self.check_excl_lends(c, argnodes, argvals, &matches[0].paramtypes);
        self.check_lend_markers(c, argnodes, &matches[0].paramtypes);
        self.check_lend_rights(argnodes, &matches[0].paramtypes, matches[0].sf);

        let mut armvals = argvals.to_vec();
        let mut first: Option<FnSpecId> = None;
        let mut dispatch_specs = Vec::new();
        let opt_nodes: Vec<Option<NodeId>> = argnodes.iter().map(|&n| Some(n)).collect();

        for vi in 0..n_vars {
            let mi = &matches[vi];
            let vt = self.ast.variant_type_of(et, vi, cline);
            armvals[found_u] = argvals[found_u].clone();
            armvals[found_u].ty = Some(if byref {
                self.ast.ref_to(vt, cline, false)
            } else {
                vt
            });
            let spec = self.get_or_create_spec(mi, &mut armvals, c, &opt_nodes);
            self.apply_callee_shrinks(c, spec, &armvals, name, &opt_nodes);
            self.apply_callee_grows(c, spec, &armvals, name);

            if let Some(first_spec) = first {
                let first_rets = self.ast.fnspecs[first_spec].rets.clone();
                let spec_rets = self.ast.fnspecs[spec].rets.clone();
                if spec_rets.len() != first_rets.len() {
                    self.error(
                        c,
                        format!("case functions of {name} disagree on return counts"),
                    );
                }
                for r in 0..spec_rets.len() {
                    if !self.type_eq(spec_rets[r], first_rets[r]) {
                        let (s_str, f_str) =
                            (self.type_str(spec_rets[r]), self.type_str(first_rets[r]));
                        self.error(c, format!("case functions of {name} disagree on return types: {s_str} vs {f_str}"));
                    }
                }
                for p in 0..matches[vi].paramtypes.len() {
                    if p != found_u
                        && !self.type_eq(matches[vi].paramtypes[p], matches[0].paramtypes[p])
                    {
                        self.error(
                            c,
                            format!(
                                "case functions of {name} disagree on non-dispatch parameter types"
                            ),
                        );
                    }
                }
            } else {
                first = Some(spec);
            }
            dispatch_specs.push(spec);
        }

        if let Some(ci) = &mut self.ast.nodes[c].call_info {
            ci.dispatch = dispatch_specs.clone();
        }

        if let Some(cur) = self.frames.last().and_then(|f| f.spec)
            && self.ast.fnspecs[cur].in_cycle
        {
            let cur_head = self.cycle_head(cur);
            let mut into = None;
            for &spec in &dispatch_specs {
                if self.ast.fnspecs[spec].in_cycle && self.cycle_head(spec) == cur_head {
                    into = Some(spec);
                }
            }
            if let Some(into_spec) = into {
                for (vi, m) in matches.iter().enumerate().take(n_vars) {
                    let vt = self.ast.variant_type_of(et, vi, cline);
                    if matches!(
                        self.ast.types[m.paramtypes[found_u]].kind,
                        TypeKind::Ref { .. }
                    ) || !self.needs_cycle_stack(vt)
                    {
                        continue;
                    }
                    let fi = self.frames.len().saturating_sub(1);
                    let fn_name = self.frame_fn_name(fi);
                    let into_name = &self.ast.functions[self.ast.fnspecs[into_spec].sf].name;
                    let param_name = &self.ast.functions[m.sf.unwrap()].params[found_u].name;
                    let vt_str = self.type_str(vt);
                    self.error(c, format!("{fn_name} calls into its recursive cycle through {into_name} while case parameter {param_name} holds a by-value copy of non-fixed-size {vt_str} (§7.8): take it by reference: {vt_str}&"));
                }
            }
        }

        let argsreach = self.reachable;
        self.reachable = entryreach;
        let found_node = argnodes[found_u];
        self.recheck_args(c, (cands, None), &mut matches[0], argnodes, found, |tc| {
            let mut byreference = false;
            if let Some(ci) = &tc.ast.nodes[c].call_info {
                for &sp in &ci.dispatch {
                    if sp < tc.ast.fnspecs.len() && found_u < tc.ast.fnspecs[sp].arg_types.len() {
                        byreference = byreference
                            || matches!(
                                tc.ast.types[tc.ast.fnspecs[sp].arg_types[found_u]].kind,
                                TypeKind::Ref { .. }
                            );
                    }
                }
            }
            let rec_val = if byreference {
                argvals[found_u].clone()
            } else {
                tc.decay_ref(&argvals[found_u])
            };
            tc.record_val(found_node, &rec_val);
        });

        for &spec in &dispatch_specs {
            self.check_callee_relative(c, spec, argvals);
        }
        self.callees_return(c, &dispatch_specs, argsreach);

        let mut results: Vec<Val> = Vec::new();
        let mut reached: Vec<bool> = Vec::new();
        for &spec in &dispatch_specs {
            self.call_result(c, spec, argvals);
            let ret_len = self.lastcallrets.len();
            results.resize(ret_len, Val::default());
            reached.resize(ret_len, false);
            for r in 0..ret_len {
                let reaches = self.ast.fnspecs[spec].in_progress
                    || (r < self.ast.fnspecs[spec].record.ret_roots.len()
                        && self.ast.fnspecs[spec].record.ret_roots[r].set);
                let lcr = self.lastcallrets[r].clone();
                let merged = self.merge_vals(&results[r], reached[r], &lcr, reaches, c, true);
                results[r] = merged;
                reached[r] = reached[r] || reaches;
            }
        }
        self.lastcallrets = results.clone();
        if results.is_empty() {
            self.void_val()
        } else {
            results[0].clone()
        }
    }

    pub fn load_slice_args(&mut self, argvals: &mut [Val], ptypes: &[TypeId]) {
        let limit = argvals.len().min(ptypes.len());
        for i in 0..limit {
            if matches!(self.ast.types[ptypes[i]].kind, TypeKind::Slice { .. })
                && let Some(ty) = argvals[i].ty
                && self.is_plain_ref(ty)
                && let Some(sub) = self.ast.types[ty].ref_sub()
                && matches!(self.ast.types[sub].kind, TypeKind::Slice { .. })
            {
                let sv = self.slot_view(&argvals[i], sub);
                argvals[i].prov = sv;
            }
        }
    }

    pub fn ref_slice_args(&mut self, argvals: &mut [Val], ptypes: &[TypeId], at: Line) {
        let limit = argvals.len().min(ptypes.len());
        for i in 0..limit {
            let pt = ptypes[i];
            if !self.is_plain_ref(pt) {
                continue;
            }
            let sub = self.ast.types[pt].ref_sub().unwrap();
            if !matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }) {
                continue;
            }
            if self.binds_ref(&argvals[i], Some(pt)) {
                self.slot_roots(&mut argvals[i]);
                let plain = self.ast.plain_of(argvals[i].ty.unwrap());
                let ref_ty = self.ast.ref_to(plain, at, false);
                self.ast.types[ref_ty].cq = !argvals[i].prov.writable;
                argvals[i].ty = Some(ref_ty);
                argvals[i].lvalue = false;
            }
            self.note_held(&mut argvals[i], sub);
        }
    }

    pub fn note_held(&mut self, av: &mut Val, slice: TypeId) {
        let root = av.root(&self.ast.vardefs);
        if av.hasheld && self.is_temp(root) {
            return;
        }
        av.held = self.slot_view(av, slice);
        av.hasheld = true;
    }

    pub fn has_view(&mut self, av: &mut Val, pt: TypeId, reach: i32, sf: FnId) -> bool {
        // Whether `sf` is recursive is asked last, where it decides: a read
        // of it as false is recorded (fn_is_rec), and the tests before it
        // change nothing.
        if self.ast.functions[sf].is_extern || !self.is_plain_ref(pt) {
            return false;
        }
        let sub = self.ast.types[pt].ref_sub().unwrap();
        if !matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }) && !self.holds_plain_ref(sub)
        {
            return false;
        }
        if av.prov.roots.alts.len() != 1 {
            return false;
        }
        let r = av.root(&self.ast.vardefs);
        let Some(r) = r else {
            return false;
        };
        if (!av.prov.roots.alts[0].exact && !self.is_temp(Some(r)))
            || self.class_depth(Some(r)) <= reach
        {
            return false;
        }
        if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }) {
            let r_ty = self.ast.vardefs[r].ty;
            let cond = if let Some(rt) = r_ty {
                matches!(self.ast.types[rt].kind, TypeKind::Slice { .. })
            } else {
                self.is_temp(Some(r)) || self.ast.vardefs[r].held_slice.is_some()
            };
            if !cond || self.fn_is_rec(sf) {
                return false;
            }
            if !av.hasheld {
                self.note_held(av, sub);
            }
        } else {
            let r_ty = self.ast.vardefs[r].ty;
            let cond = if self.is_temp(Some(r)) {
                false
            } else if let Some(rt) = r_ty {
                !self.ast.types[rt].is_ref_or_slice()
            } else {
                self.ast.vardefs[r].held_holder.is_some()
            };
            if !cond {
                return false;
            }
            let held = self.held_at(&av.roots, false);
            if !held.exact() || self.fn_is_rec(sf) {
                return false;
            }
            av.held.roots.take_alts(&held);
            av.held.writable = true;
            let holder_cbv = self.ast.vardefs[r]
                .held_holder
                .is_some_and(|h| self.ast.vardefs[h].content_byte_view);
            av.held.byte_view = self.ast.vardefs[r].content_byte_view || holder_cbv;
            av.hasheld = true;
        }
        true
    }
}
