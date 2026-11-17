use super::state::*;
use crate::ast::*;

#[derive(Clone, Copy)]
enum MemberRef {
    Root(usize),
    View(usize),
}

impl<'a> TypeCheck<'a> {
    pub fn env_reach(&self, mi: &MatchInfo) -> i32 {
        let mut reach = 0;
        let mut add = |env: Option<FnSpecId>, fi: isize| {
            if env.is_none() && fi < 0 {
                return;
            }
            let open = if fi < 0 || (fi + 1) as usize == self.frames.len() {
                self.cur_depth()
            } else {
                self.frames[(fi + 1) as usize].scopebase as i32
            };
            reach = reach.max(open);
        };
        add(mi.env, self.lex_frame_sf(mi.env, mi.sf.unwrap()));
        for (_, fb) in &mi.fnvals {
            add(fb.env, self.lex_frame_fb(fb));
        }
        reach
    }

    pub fn get_or_create_spec(
        &mut self,
        mi: &MatchInfo,
        argvals: &mut Vec<Val>,
        callnode: NodeId,
    ) -> FnSpecId {
        let sf = mi.sf.unwrap();
        if self.ast.functions[sf].broken_sig {
            self.abandon();
        }
        self.become_frame_args(&mi.paramtypes, argvals, callnode);
        if self.ast.functions[sf].is_nested
            && self.lex_frame_sf(mi.env, sf) >= 0
            && !self.declsiteof.contains_key(&(mi.env, sf))
        {
            let sf_name = &self.ast.functions[sf].name;
            let where_str = self.where_line(self.ast.functions[sf].line);
            self.error(callnode, format!("{sf_name} (declared at {where_str}) is called before its declaration is reached (§7.5)"));
        }
        let narrowedenv = self.narrowed_optionals(mi);
        let p_count = mi.paramtypes.len();
        let mut roots = vec![RootArg::default(); p_count];
        let mut views = vec![
            RootArg {
                cls: -1,
                ..Default::default()
            };
            p_count
        ];
        let mut argroots: Vec<Option<VarDefId>> = vec![None; p_count];
        let mut distinct: Vec<VarDefId> = Vec::new();
        let mut members: Vec<(MemberRef, bool, VarDefId)> = Vec::new();

        // An `excl` parameter's target is disjoint from what the other
        // parameters reach (§9.6): its roots form classes of their own,
        // whatever the call passes (the call's lend check judges that).
        let excl_params: Vec<bool> = mi
            .paramtypes
            .iter()
            .map(|&t| {
                self.ast.types[t].excl && matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            })
            .collect();
        let param_of = |m: MemberRef| match m {
            MemberRef::Root(i) | MemberRef::View(i) => i,
        };
        let classify = |tc: &Self,
                        m_ref: MemberRef,
                        exact: bool,
                        r: Option<VarDefId>,
                        distinct: &mut Vec<VarDefId>,
                        members: &mut Vec<(MemberRef, bool, VarDefId)>,
                        roots: &mut [RootArg],
                        views: &mut [RootArg]|
         -> i32 {
            let Some(r) = r else {
                return 0;
            };
            let mut idx = -1;
            if exact {
                let mine = param_of(m_ref);
                for &(m, m_exact, mr) in members.iter() {
                    let theirs = param_of(m);
                    let apart = mine != theirs
                        && (excl_params.get(mine) == Some(&true)
                            || excl_params.get(theirs) == Some(&true));
                    if mr == r && m_exact && !apart {
                        let cls = match m {
                            MemberRef::Root(i) => roots[i].cls,
                            MemberRef::View(i) => views[i].cls,
                        };
                        idx = cls - 1;
                        break;
                    }
                }
            }
            if idx < 0 {
                let mut ins = distinct.len();
                while ins > 0 && tc.class_depth(Some(distinct[ins - 1])) > tc.class_depth(Some(r)) {
                    ins -= 1;
                }
                distinct.insert(ins, r);
                for &(m, _, _) in members.iter() {
                    let cls = match m {
                        MemberRef::Root(i) => &mut roots[i].cls,
                        MemberRef::View(i) => &mut views[i].cls,
                    };
                    if *cls > ins as i32 {
                        *cls += 1;
                    }
                }
                idx = ins as i32;
            }
            members.push((m_ref, exact, r));
            idx + 1
        };

        for i in 0..p_count {
            let pt = mi.paramtypes[i];
            let isrs = self.ast.types[pt].is_ref_or_slice();
            let holder = !isrs && self.holds_plain_ref(pt);
            if !isrs && !holder {
                continue;
            }
            let ar = if holder {
                self.contents_of(&argvals[i])
            } else {
                argvals[i].as_roots().clone()
            };
            let r = ar.root(&self.ast.vardefs);
            argroots[i] = r;
            // Through a const reference to a slice slot, the slice keeps
            // the slot's writability (`const` is shallow, §9.5); the slot
            // itself is read-only by its type.
            let shallow = self.ast.types[pt].ref_sub().is_some_and(|s| {
                matches!(self.ast.types[s].kind, TypeKind::Slice { .. }) && !self.ast.types[s].cq
            });
            // An adaptable float `let` has no writable reference (§6.3): a
            // parameter written without a right takes it read-only (§9.5,
            // §9.7).
            let adapts = ar
                .alts
                .iter()
                .any(|a| a.root.is_some_and(|d| self.adaptable_let(d)));
            let mut ra = RootArg::default();
            ra.unknown = if isrs { ar.none() } else { ar.unknown() };
            ra.writable =
                argvals[i].prov.writable && !adapts && (!self.ast.types[pt].cq || shallow);
            ra.reusable = if self.ast.types[pt].carries_pool(&self.ast.types) {
                argvals[i].prov.reusable
            } else {
                0
            };
            ra.exact = ar.exact();
            ra.held_exact = holder && ra.exact && (r.is_none() || !self.fn_is_rec(sf));

            let pointee = if isrs {
                Some(self.pointee_of(pt))
            } else {
                None
            };
            let gsroot = ar.any(|a| {
                if !self.is_grow_shrink_root(a.root) {
                    return false;
                }
                if pointee.is_none()
                    || argvals[i].prov.byte_view
                    || self.contains_grow_shrink(pointee.unwrap())
                {
                    return true;
                }
                self.grow_shrink_can_hold(a.root.unwrap(), pointee)
                    || (!a.exact
                        && self.bound_reaches_grow_shrink(a.root.unwrap(), pointee.unwrap(), false))
            });
            let gspointee = isrs
                && ar.any(|a| {
                    if a.exact {
                        false
                    } else {
                        let pt_p = self.pointee_of(pt);
                        self.contains_grow_shrink(pt_p)
                    }
                });
            ra.grow_shrink = gsroot
                || gspointee
                || (isrs && self.grow_shrink_taint(&argvals[i].prov, pt, None).is_some());
            ra.gs_via = ra.grow_shrink && !(ar.exact() && self.is_grow_shrink_root(r));
            if ra.grow_shrink
                && !ra.gs_via
                && let Some(r_id) = r
            {
                if let Some(r_ty) = self.ast.vardefs[r_id].ty {
                    self.grow_shrink_elems(r_ty, &mut ra.gs_elems);
                } else {
                    ra.gs_elems = self.ast.vardefs[r_id].gs_elems.clone();
                }
                ra.gs_via = ra.gs_elems.is_empty();
            }
            ra.slot_read = (gsroot || gspointee) && ar.all_slot_read();
            ra.byte_view = argvals[i].prov.byte_view
                || (matches!(self.ast.types[pt].kind, TypeKind::Ref { .. })
                    && matches!(
                        self.ast.types[self.ast.types[pt].ref_sub().unwrap()].kind,
                        TypeKind::Slice { .. }
                    )
                    && ar.any(|a| {
                        a.root.is_some_and(|rt| {
                            self.ast.vardefs[rt]
                                .ty
                                .is_some_and(|rty| self.ast.types[rty].is_ref_or_slice())
                                && self.ast.vardefs[rt].ref_prov.byte_view
                        })
                    }));
            if ra.exact {
                ra.pools = self.pools_of(r);
            }
            let ra_exact = ra.exact;
            roots[i] = ra;
            let cls = classify(
                self,
                MemberRef::Root(i),
                ra_exact,
                r,
                &mut distinct,
                &mut members,
                &mut roots,
                &mut views,
            );
            roots[i].cls = cls;
        }

        for i in 0..roots.len() {
            let Some(r) = argroots[i] else {
                continue;
            };
            if self.ast.vardefs[r].component_owner.is_none() || !roots[i].exact {
                continue;
            }
            for j in 0..roots.len() {
                let pt = mi.paramtypes[j];
                if !roots[j].exact
                    || argroots[j] != self.ast.vardefs[r].component_owner
                    || !matches!(self.ast.types[pt].kind, TypeKind::Ref { .. })
                    || self.class_of(self.ast.types[pt].ref_sub().unwrap()) != SizeClass::Root
                {
                    continue;
                }
                roots[i].owner_param = j as i32;
                roots[i].owner_field = self.ast.vardefs[r].component_field;
                break;
            }
        }

        let reach = self.env_reach(mi);
        for i in 0..p_count {
            let pt = mi.paramtypes[i];
            if !self.has_view(&mut argvals[i], pt, reach, sf) {
                continue;
            }
            let hp = argvals[i].held.clone();
            let hr = hp.roots.root(&self.ast.vardefs);
            let mut va = RootArg {
                cls: -1,
                ..Default::default()
            };
            va.unknown = hp.roots.none();
            va.writable = hp.writable && !self.ast.types[self.ast.types[pt].ref_sub().unwrap()].cq;
            va.reusable = if self.ast.types[self.ast.types[pt].ref_sub().unwrap()]
                .carries_pool(&self.ast.types)
            {
                hp.reusable
            } else {
                0
            };
            va.exact = hp.roots.exact();
            let contents = self.ast.types[pt].ref_sub().unwrap();
            va.held_exact = !matches!(self.ast.types[contents].kind, TypeKind::Slice { .. })
                && hp.roots.exact();
            let gsroot = hp.roots.any(|a| self.is_grow_shrink_root(a.root));
            let holder = !matches!(self.ast.types[contents].kind, TypeKind::Slice { .. });
            let gspointee = !holder
                && hp.roots.any(|a| {
                    if a.exact {
                        false
                    } else {
                        let pt_c = self.pointee_of(contents);
                        self.contains_grow_shrink(pt_c)
                    }
                });
            va.grow_shrink = gsroot
                || gspointee
                || (!holder && self.grow_shrink_taint(&hp, contents, None).is_some());
            va.gs_via = va.grow_shrink && !(hp.roots.exact() && self.is_grow_shrink_root(hr));
            if va.grow_shrink
                && !va.gs_via
                && let Some(hr_id) = hr
            {
                if let Some(hr_ty) = self.ast.vardefs[hr_id].ty {
                    self.grow_shrink_elems(hr_ty, &mut va.gs_elems);
                } else {
                    va.gs_elems = self.ast.vardefs[hr_id].gs_elems.clone();
                }
                va.gs_via = va.gs_elems.is_empty();
            }
            va.slot_read = (gsroot || gspointee) && hp.roots.all_slot_read();
            va.byte_view = hp.byte_view;
            if va.exact {
                va.pools = self.pools_of(hr);
            }
            let va_exact = va.exact;
            views[i] = va;
            let cls = classify(
                self,
                MemberRef::View(i),
                va_exact,
                hr,
                &mut distinct,
                &mut members,
                &mut roots,
                &mut views,
            );
            views[i].cls = cls;
        }

        for i in 0..roots.len() {
            let ra_cls = roots[i].cls;
            if ra_cls <= 0 || !roots[i].exact {
                continue;
            }
            let mut elems = Vec::new();
            for (j, r) in roots.iter().enumerate() {
                if r.cls == ra_cls {
                    self.append_array_elems_reached(mi.paramtypes[j], &mut elems);
                }
            }
            for e in elems {
                if self.one_array_of(argroots[i].unwrap(), e) {
                    roots[i].one_array.push(e);
                }
            }
        }

        let mut depthkeys = vec![0i32; distinct.len()];
        if !self.ast.functions[sf].is_extern {
            let mut rank = 0usize;
            for k in 0..distinct.len() {
                let d = self.class_depth(Some(distinct[k]));
                if d <= reach {
                    depthkeys[k] = d;
                    continue;
                }
                if k == 0 || self.class_depth(Some(distinct[k - 1])) != d {
                    rank += 1;
                }
                depthkeys[k] = -(rank as i32);
            }
        }
        for (m, _, _) in &members {
            let ra_cls = match m {
                MemberRef::Root(idx) => roots[*idx].cls,
                MemberRef::View(idx) => views[*idx].cls,
            };
            let cls_idx = (ra_cls - 1) as usize;
            let d = self.class_depth(Some(distinct[cls_idx]));
            let dk = depthkeys[cls_idx];
            match m {
                MemberRef::Root(idx) => {
                    roots[*idx].depth = d;
                    roots[*idx].depth_key = dk;
                }
                MemberRef::View(idx) => {
                    views[*idx].depth = d;
                    views[*idx].depth_key = dk;
                }
            }
        }

        let mut classes: Vec<Option<(FnSpecId, usize)>> = vec![None; roots.len()];
        for i in 0..roots.len() {
            let Some(r) = argroots[i] else {
                continue;
            };
            for fi in (0..self.frames.len()).rev() {
                if classes[i].is_some() {
                    break;
                }
                let Some(f_spec) = self.frames[fi].spec else {
                    continue;
                };
                for (j, &p_vd) in self.ast.fnspecs[f_spec].params.iter().enumerate() {
                    let p_root = self.ast.vardefs[p_vd]
                        .ref_prov
                        .roots
                        .root(&self.ast.vardefs);
                    if self.projected_from(Some(r), p_root) {
                        classes[i] = Some((f_spec, j));
                        break;
                    }
                }
            }
        }

        let within = |tc: &Self, mut s: Option<FnSpecId>, p: FnSpecId| -> bool {
            while let Some(cur) = s {
                if cur == p {
                    return true;
                }
                s = tc.ast.fnspecs[cur].lex_parent;
            }
            false
        };
        let fat = |tc: &mut Self, i: usize| -> bool {
            if argroots[i].is_none() {
                return false;
            }
            let pt = mi.paramtypes[i];
            if !matches!(
                tc.ast.types[pt].kind,
                TypeKind::Ref {
                    len_storage: None,
                    ..
                }
            ) {
                return false;
            }
            let sub = tc.ast.types[pt].ref_sub().unwrap();
            let cls = tc.class_of(sub);
            cls == SizeClass::Resizable || cls == SizeClass::Root
        };
        let mut owner: Option<FnSpecId> = None;
        let mut external = false;
        for (i, cls) in classes.iter().enumerate().take(roots.len()) {
            if !fat(self, i) || cls.is_none() {
                continue;
            }
            let c_owner = cls.unwrap().0;
            external = external || (owner.is_some() && owner != Some(c_owner));
            owner = Some(c_owner);
        }
        for i in 0..roots.len() {
            let Some(r) = argroots[i] else {
                continue;
            };
            if owner.is_some()
                && fat(self, i)
                && classes[i].is_none()
                && !(self.ast.vardefs[r]
                    .owner_spec
                    .is_some_and(|os| within(self, Some(os), owner.unwrap())))
            {
                external = true;
            }
        }
        for i in 0..roots.len() {
            let Some(r) = argroots[i] else {
                continue;
            };
            if let Some(cls) = classes[i] {
                roots[i].concrete = !external;
                roots[i].via.push(cls);
            } else {
                let is_global = self.ast.vardefs[r].is_global;
                let owner_spec = self.ast.vardefs[r].owner_spec;
                roots[i].concrete = (is_global || owner_spec.is_some())
                    && (owner.is_none()
                        || (!external
                            && owner_spec
                                .is_some_and(|os| within(self, Some(os), owner.unwrap()))));
            }
        }

        let specs = self.ast.functions[sf].specs.clone();
        for &spec in &specs {
            if self.ast.fnspecs[spec].lex_parent != mi.env {
                continue;
            }
            if !self.ast.fnspecs[spec].in_progress
                && self.ast.fnspecs[spec].narrowed_env != narrowedenv
            {
                continue;
            }
            if !self.ast.fnspecs[spec].in_progress
                && !self.ast.fnspecs[spec].stale
                && !self.ast.fnspecs[spec].failed
                && (self.ast.fnspecs[spec].stores_out || !self.env_unchanged(spec))
            {
                continue;
            }
            if self.ast.fnspecs[spec].stale {
                let ch = self.cycle_head(spec);
                if !self.ast.fnspecs[ch].in_progress {
                    continue;
                }
            }
            let spec_arg_types = self.ast.fnspecs[spec].arg_types.clone();
            if !self.type_args_eq(&spec_arg_types, &mi.paramtypes) {
                continue;
            }
            let spec_bindings = self.ast.fnspecs[spec].bindings.clone();
            if !self.bindings_eq(&spec_bindings, &mi.bindings) {
                continue;
            }
            if self.ast.fnspecs[spec].lit_params != mi.litparams {
                continue;
            }
            if self.ast.fnspecs[spec].fn_vals.len() != mi.fnvals.len() {
                continue;
            }
            let fvok =
                (0..mi.fnvals.len()).all(|i| self.ast.fnspecs[spec].fn_vals[i].1 == mi.fnvals[i].1);
            if !fvok {
                continue;
            }

            let mut rootsok =
                self.ast.fnspecs[spec].roots == roots && self.ast.fnspecs[spec].views == views;
            for i in 0..roots.len() {
                if rootsok {
                    let s_r_gs = self.ast.fnspecs[spec].roots[i].gs_elems.clone();
                    let s_v_gs = self.ast.fnspecs[spec].views[i].gs_elems.clone();
                    let s_r_oa = self.ast.fnspecs[spec].roots[i].one_array.clone();
                    rootsok = self.type_args_eq(&s_r_gs, &roots[i].gs_elems)
                        && self.type_args_eq(&s_v_gs, &views[i].gs_elems)
                        && self.type_args_eq(&s_r_oa, &roots[i].one_array);
                }
            }
            let mut onearrayok = true;
            let n_min = roots.len().min(self.ast.fnspecs[spec].roots.len());
            for (i, r) in roots.iter().enumerate().take(n_min) {
                let s_r_oa = self.ast.fnspecs[spec].roots[i].one_array.clone();
                for e in s_r_oa {
                    let has = r.one_array.iter().any(|&f| self.type_eq(e, f));
                    onearrayok = onearrayok && has;
                }
            }
            if !onearrayok {
                continue;
            }

            let mut depthsok = rootsok;
            for i in 0..roots.len() {
                if depthsok {
                    depthsok = self.ast.fnspecs[spec].roots[i].depth_key == roots[i].depth_key
                        && self.ast.fnspecs[spec].views[i].depth_key == views[i].depth_key;
                }
            }
            if !depthsok && !self.ast.fnspecs[spec].in_progress {
                continue;
            }
            // A back edge that groups the arguments' roots otherwise than the
            // entry did cannot reuse a body checked for that grouping: it is
            // checked as a call of its own (§7.8).
            if self.ast.fnspecs[spec].in_progress
                && !same_grouping(&self.ast.fnspecs[spec].roots, &roots, |i| {
                    mi.paramtypes
                        .get(i)
                        .is_some_and(|&t| self.ast.types[t].is_ref_or_slice())
                })
            {
                continue;
            }
            // So does one passing a pool rooted elsewhere than the entry's:
            // it calls another specialization (§7.8).
            if self.ast.fnspecs[spec].in_progress && self.pool_args_moved(spec, argvals) {
                continue;
            }

            let mut needsok = true;
            for &target in &self.ast.fnspecs[spec].needs {
                let target_sf = self.ast.fnspecs[target].sf;
                for i in (0..self.frames.len()).rev() {
                    if self.frames[i].sf != Some(target_sf) || self.frames[i].isfunval {
                        continue;
                    }
                    needsok = needsok && self.frames[i].spec == Some(target);
                    break;
                }
            }
            if !needsok && !self.ast.fnspecs[spec].in_progress {
                continue;
            }

            if self.ast.fnspecs[spec].failed {
                self.abandon();
            }

            for i in 0..roots.len().min(self.ast.fnspecs[spec].roots.len()) {
                let sr = &mut self.ast.fnspecs[spec].roots[i];
                sr.exact = sr.exact && roots[i].exact;
                sr.concrete = sr.concrete && roots[i].concrete && rootsok;
                for &v in &roots[i].via {
                    if !sr.via.contains(&v) {
                        sr.via.push(v);
                    }
                }
                if rootsok {
                    self.ast.fnspecs[spec].views[i].exact =
                        self.ast.fnspecs[spec].views[i].exact && views[i].exact;
                }
            }
            if self.ast.fnspecs[spec].in_progress {
                for &v in &self.ast.fnspecs[spec].narrowed_env {
                    if self.ast.vardefs[v].narrowed.is_none() {
                        let vname = &self.ast.vardefs[v].name;
                        self.error(
                            callnode,
                            format!(
                                "recursive call requires optional {vname} to remain narrowed (§3.8)"
                            ),
                        );
                    }
                }
                self.validate_cycle(spec, callnode);
                self.validate_pool_args(spec, argvals, callnode);
                self.validate_thread_args(spec, argvals, callnode);
            } else if self.ast.fnspecs[self.cycle_head(spec)].in_progress {
                self.join_cycle(spec, callnode);
                self.validate_thread_args(spec, argvals, callnode);
            }
            if self.ast.fnspecs[spec].in_progress
                || self.ast.fnspecs[self.cycle_head(spec)].in_progress
                || self.ast.fnspecs[spec].stale
            {
                let mut path = Vec::new();
                for f in &self.frames {
                    if !f.isfunval
                        && let (Some(f_sf), Some(sp)) = (f.sf, f.spec)
                    {
                        path.push((f_sf, sp));
                    }
                }
                self.ast.fnspecs[spec].need_edges.push((callnode, path));
            }
            self.validate_needs(spec, callnode);
            self.note_lit_args(spec, argvals, callnode);
            if self.ast.fnspecs[spec].stale {
                self.ast.fnspecs[spec].stale = false;
                let is_call = matches!(self.ast.nodes[callnode].kind, NodeKind::Call { .. });
                self.check_spec_body_once(
                    spec,
                    Some(argvals),
                    self.ast.nodes[callnode].line,
                    if is_call { Some(callnode) } else { None },
                );
            } else if !self.ast.fnspecs[spec].in_progress {
                self.replay_outer_exits(spec);
                self.replay_env_exits(spec);
            }
            self.note_callee_env_reads(spec);
            return spec;
        }

        let nested = self.ast.functions[sf]
            .specs
            .iter()
            .filter(|&&s| self.ast.fnspecs[s].in_progress)
            .count();
        if nested >= MAXNESTEDSPECS {
            let mut inst = String::new();
            self.dump_instance(
                &mut inst,
                sf,
                &mi.paramtypes,
                &mi.litparams,
                &mi.bindings,
                &mi.fnvals,
            );
            let qname = &self.ast.functions[sf].qname;
            self.error(callnode, format!("instantiating {inst} would put more than {MAXNESTEDSPECS} specializations of {qname} in progress on this call path: a recursive call must reach a finite set of instantiations (§7.8)"));
        }
        let spec = self.ast.new_fn_spec(sf);
        self.ast.fnspecs[spec].sf = sf;
        self.ast.fnspecs[spec].lex_parent = mi.env;
        self.ast.fnspecs[spec].narrowed_env = narrowedenv;
        self.ast.fnspecs[spec].arg_types = mi.paramtypes.clone();
        self.ast.fnspecs[spec].roots = roots;
        self.ast.fnspecs[spec].views = views;
        self.ast.fnspecs[spec].lit_params = mi.litparams.clone();
        self.ast.fnspecs[spec].fn_vals = mi.fnvals.clone();
        self.ast.fnspecs[spec].bindings = mi.bindings.clone();
        self.note_lit_args(spec, argvals, callnode);
        self.ast.functions[sf].specs.push(spec);
        let is_call = matches!(self.ast.nodes[callnode].kind, NodeKind::Call { .. });
        self.check_spec_body(
            spec,
            Some(argvals),
            self.ast.nodes[callnode].line,
            if is_call { Some(callnode) } else { None },
        );
        self.note_callee_env_reads(spec);
        spec
    }
}

/// Whether call `b` keeps together every pair of parameters whose roots
/// the body's entry `a` gave one class: a body that took them to share
/// storage does not hold for a call that splits them.
fn same_grouping(a: &[RootArg], b: &[RootArg], refs: impl Fn(usize) -> bool) -> bool {
    let n = a.len().min(b.len());
    (0..n).filter(|&i| refs(i)).all(|i| {
        (i + 1..n).filter(|&j| refs(j)).all(|j| {
            let ga = a[i].cls >= 0 && a[i].cls == a[j].cls;
            let gb = b[i].cls >= 0 && b[i].cls == b[j].cls;
            !ga || gb
        })
    })
}
