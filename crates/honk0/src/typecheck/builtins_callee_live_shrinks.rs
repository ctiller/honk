use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn note_live_shrink(&mut self, ls: LiveShrink, current: FnSpecId) -> bool {
        let (Some(s), Some(l)) = (ls.shrunk, ls.live) else {
            return true;
        };
        if self.is_temp(Some(s)) || self.is_temp(Some(l)) {
            return true;
        }

        let outside = |tc: &Self, v: VarDefId| {
            tc.is_class_root(Some(v))
                || (tc.ast.vardefs[v].ty.is_some()
                    && (tc.ast.vardefs[v].is_global
                        || tc.ast.vardefs[v].owner_spec != Some(current)))
        };

        if ls.contents {
            if !outside(self, s) {
                return true;
            }
        } else {
            if self.different_components(
                Some(l),
                ls.live_exact || ls.live_projected,
                Some(s),
                ls.shrunk_exact,
            ) {
                return true;
            }
            let moves = ls.in_place
                && ls
                    .pointee
                    .is_some_and(|pt| self.class_of(pt) != SizeClass::Fixed);
            let mut mayfree = if moves {
                self.shrink_may_move(s, ls.bound, ls.pointee)
            } else {
                self.shrink_may_free(s, ls.bound, ls.grow_only, ls.pointee, ls.byte_view)
            };

            if !mayfree && !ls.shrunk_exact && ls.bound.is_none() {
                let mut reach = Vec::new();
                self.bound_reach(s, &mut reach);
                for t in reach {
                    let Some(arr) = self.resizable_array_in(t) else {
                        continue;
                    };
                    mayfree = mayfree
                        || if moves {
                            self.shrink_may_move(s, Some(t), ls.pointee)
                        } else {
                            self.grow_only_tail(arr) == ls.grow_only
                                && self.shrink_may_free(
                                    s,
                                    Some(arr),
                                    ls.grow_only,
                                    ls.pointee,
                                    ls.byte_view,
                                )
                        };
                }
            }
            if !mayfree {
                return true;
            }
            if let Some(bound) = ls.bound
                && let Some(ty) = self.ast.vardefs[l].ty
                && ls.live_exact
            {
                let loaded = self.load_type(ty);
                if !self.can_contain(loaded, bound) {
                    return true;
                }
            }
            if self.may_alias_roots_in(
                Some(l),
                ls.live_exact,
                Some(s),
                ls.shrunk_exact,
                Some(current),
            ) == Alias::No
            {
                return true;
            }
            if s == l
                || (!self.is_class_root(Some(s)) && !self.is_class_root(Some(l)))
                || !outside(self, s)
                || !outside(self, l)
            {
                return false;
            }
        }

        let n_existing = self.ast.fnspecs[current].record.live_shrinks.len();
        for idx in 0..n_existing {
            let e = self.ast.fnspecs[current].record.live_shrinks[idx].clone();
            if e.shrunk != Some(s)
                || e.live != Some(l)
                || e.bound.is_some() != ls.bound.is_some()
                || e.contents != ls.contents
                || e.in_place != ls.in_place
                || e.grow_only != ls.grow_only
            {
                continue;
            }
            if let (Some(eb), Some(lb)) = (e.bound, ls.bound)
                && !self.type_eq(eb, lb)
            {
                continue;
            }
            if ls.contents {
                match (e.pointee, ls.pointee) {
                    (Some(ep), Some(lp)) if !self.type_eq(ep, lp) => continue,
                    (None, Some(_)) | (Some(_), None) => continue,
                    _ => {}
                }
            }
            let same_pt = match (e.pointee, ls.pointee) {
                (Some(ep), Some(lp)) => self.type_eq(ep, lp),
                _ => false,
            };
            let entry = &mut self.ast.fnspecs[current].record.live_shrinks[idx];
            entry.shrunk_exact = entry.shrunk_exact && ls.shrunk_exact;
            entry.live_exact = entry.live_exact && ls.live_exact;
            entry.live_projected = entry.live_projected && ls.live_projected;
            if entry.pointee.is_some() && !same_pt {
                entry.pointee = None;
            }
            entry.byte_view = entry.byte_view || ls.byte_view;
            return true;
        }

        self.ast.fnspecs[current].record.live_shrinks.push(ls);
        true
    }

    pub fn apply_callee_live_shrinks(
        &mut self,
        at: NodeId,
        spec: FnSpecId,
        argvals: &[Val],
        name: &str,
    ) {
        let Some(record) = self.record_of(spec) else {
            return;
        };
        if record.live_shrinks.is_empty() {
            return;
        }
        let live_shrinks = record.live_shrinks.clone();
        let caller = self.cur_real_frame().spec;

        let mut args: Vec<Roots> = Vec::with_capacity(argvals.len());
        let mut views: Vec<Roots> = Vec::with_capacity(argvals.len());
        let mut temps: TempHolds = Vec::new();

        let n_types = self.ast.fnspecs[spec].arg_types.len();
        for (q, arg_val) in argvals.iter().enumerate().take(n_types) {
            let arg_ty = self.ast.fnspecs[spec].arg_types[q];
            args.push(self.class_arg_roots(arg_ty, arg_val));
            let v_roots = if self.view_class_of(spec, q).is_some() {
                arg_val.held.roots.clone()
            } else {
                Roots::default()
            };
            views.push(v_roots);
            let mut held = ReadBack::default();
            if self.temp_contents(arg_val, &mut held)
                && let Some(r) = arg_val.root(&self.ast.vardefs)
            {
                temps.push((r, held.roots));
            }
        }

        // Each conflict found, and whether what stays live is known to
        // hold anything into the shrunk storage: that one is reported.
        let mut found: Vec<(bool, String)> = Vec::new();
        for orig in live_shrinks {
            let shrunk =
                self.map_callee_roots(spec, orig.shrunk, orig.shrunk_exact, false, &args, &views);
            let live = self.map_callee_roots(
                spec,
                orig.live,
                orig.live_exact,
                orig.live_projected,
                &args,
                &views,
            );
            let shrunkat = if orig.shrunk_exact && orig.bound.is_none() {
                self.callee_storage(spec, orig.shrunk)
            } else {
                None
            };

            let liveparam = orig.live.is_some_and(|l| {
                self.ast.fnspecs[spec]
                    .params
                    .iter()
                    .any(|&p| self.ast.vardefs[p].ref_prov.roots.root(&self.ast.vardefs) == Some(l))
            });
            let slotsafe = liveparam && !orig.grow_only && !orig.in_place && !orig.contents;

            for sa in &shrunk.alts {
                let mut blameless = Vec::new();
                if live.alts.len() > 1 {
                    let mut holds = Vec::new();
                    for la in &live.alts {
                        let h = match (la.root, sa.root) {
                            (Some(l), Some(sr))
                                if self.ast.vardefs[l]
                                    .ty
                                    .is_some_and(|t| !self.ast.types[t].is_ref_or_slice()) =>
                            {
                                Some(self.holder_may_point_into((l, sr), None, 0, None, None, None))
                            }
                            _ => None,
                        };
                        holds.push((la.root, h));
                    }
                    if holds.iter().any(|(_, h)| *h == Some(true)) {
                        blameless = holds
                            .iter()
                            .filter(|(_, h)| *h == Some(false))
                            .map(|(r, _)| *r)
                            .collect();
                    }
                }
                for la in &live.alts {
                    if slotsafe && la.slotread {
                        continue;
                    }
                    let mut ls = orig.clone();
                    ls.shrunk = sa.root;
                    ls.shrunk_exact = sa.exact;
                    if !sa.exact && shrunkat.is_some() {
                        ls.bound = shrunkat;
                    }
                    ls.live = la.root;
                    ls.live_exact = la.exact;
                    ls.live_projected = la.projected;
                    if ls.shrunk.is_none() || ls.live.is_none() {
                        continue;
                    }
                    if ls.live != orig.live {
                        ls.name = self.ast.vardefs[ls.live.unwrap()].name.clone();
                    }

                    let mut contents = orig.contents;
                    let mut held = orig.pointee;
                    if !contents
                        && (orig.grow_only || orig.in_place)
                        && let Some(pointee) = orig.pointee
                        && la.classread
                    {
                        contents = true;
                        let line = self.ast.nodes[at].line;
                        held = Some(self.ast.slice_of(pointee, line));
                    }

                    let mut each: Vec<LiveShrink> = Vec::new();
                    if !contents {
                        each.push(ls);
                    } else if self.is_temp(la.root)
                        && !temps.iter().any(|(t, _)| Some(*t) == la.root)
                    {
                        let mut x = ls;
                        x.contents = false;
                        x.live = x.shrunk;
                        x.live_exact = false;
                        x.live_projected = false;
                        x.pointee = None;
                        each.push(x);
                    } else if let Some(held_ty) = held {
                        let mut lp = Prov::default();
                        lp.roots.alts = vec![*la];
                        lp.byte_view = orig.byte_view;
                        let mut vs = Vec::new();
                        self.held_views(
                            super::builtins_views_live::HeldViewsQuery {
                                p: &lp,
                                held: held_ty,
                                isvar: false,
                                temps: Some(&temps),
                                base: None,
                                arrtype: None,
                            },
                            &mut vs,
                        );
                        for w in vs {
                            for b in &w.p.roots.alts {
                                let mut x = ls.clone();
                                x.live = b.root;
                                x.live_exact = b.exact;
                                x.live_projected = b.projected;
                                x.pointee = w.pointee;
                                x.byte_view = w.p.byte_view;
                                x.contents = w.contents;
                                if x.live.is_some() {
                                    each.push(x);
                                }
                            }
                        }
                    }

                    for x in each {
                        if caller.is_some_and(|c| self.note_live_shrink(x.clone(), c)) {
                            continue;
                        }
                        // Of holder alternatives, one that holds nothing
                        // into the shrunk array is not to blame beside one
                        // that may.
                        if blameless.contains(&x.live) {
                            continue;
                        }
                        let mut arr = if x.shrunk_exact || !x.live_exact {
                            x.shrunk
                        } else {
                            x.live
                        };
                        let mut unnamed = x.bound.is_some() && arr != x.live;
                        let st = x.bound.or_else(|| {
                            x.shrunk
                                .and_then(|s| self.ast.vardefs[s].ty)
                                .map(|ty| self.load_type(ty))
                        });

                        if !x.shrunk_exact && !x.live_exact && st.is_some() {
                            let mut one = Roots::default();
                            one.set(x.shrunk, false, None, false);
                            for t in self.shrink_targets(&one, st, false, false) {
                                if t.bound
                                    || self.may_alias_roots_in(x.live, false, t.root, true, caller)
                                        == Alias::No
                                {
                                    continue;
                                }
                                arr = t.root;
                                unnamed = false;
                                break;
                            }
                        }

                        if liveparam {
                            self.report_param_overlap(at, spec, (orig.shrunk, orig.live));
                        }
                        let what = if unnamed {
                            let s_name = x
                                .shrunk
                                .map_or("".to_string(), |s| self.ast.vardefs[s].name.clone());
                            format!("an array {s_name} leads to")
                        } else {
                            arr.map_or("".to_string(), |a| self.var_display(a))
                        };

                        let shrink_verb = if x.bound.is_some() || !shrunk.exact() {
                            "may shrink "
                        } else {
                            "shrinks "
                        };
                        // The caller's own name for the live variable, unless the callee
                        // named a parameter itself.
                        let named_param = self.ast.fnspecs[spec]
                            .params
                            .iter()
                            .any(|&p| self.ast.vardefs[p].name == orig.name);
                        let passed = self.passed_variable(at, spec, &orig.name).or_else(|| {
                            // Live through what a parameter's argument holds.
                            let p = self.ast.fnspecs[spec].params.iter().copied().find(|&p| {
                                orig.live.is_some() && self.ref_root_of(p) == orig.live
                            })?;
                            let pn = self.ast.vardefs[p].name.clone();
                            (pn != orig.name)
                                .then(|| self.passed_variable(at, spec, &pn))
                                .flatten()
                        });
                        // Else the argument that reaches the live root:
                        // whose storage it is, or what that storage views or
                        // holds, other than the shrunk array's own lend.
                        let reaching = |tc: &mut Self| -> Option<String> {
                            let lr = la.root?;
                            let q = (0..args.len()).find(|&q| {
                                let roots: Vec<VarDefId> =
                                    args[q].alts.iter().filter_map(|a| a.root).collect();
                                if roots.contains(&sa.root.unwrap_or(usize::MAX)) {
                                    return false;
                                }
                                roots.iter().any(|&r| {
                                    r == lr
                                        || tc.ast.vardefs[r]
                                            .ref_prov
                                            .roots
                                            .any(|a| a.root == Some(lr))
                                        || tc.holder_may_point_into(
                                            (r, lr),
                                            None,
                                            0,
                                            None,
                                            None,
                                            None,
                                        )
                                })
                            })?;
                            let p = *tc.ast.fnspecs[spec].params.get(q)?;
                            let pn = tc.ast.vardefs[p].name.clone();
                            tc.passed_variable(at, spec, &pn)
                        };
                        let usable0 = |n: &String| *n != what && !n.starts_with('<');
                        let passed = if orig.by_param {
                            passed
                        } else {
                            match reaching(self) {
                                Some(n) if usable0(&n) => Some(n),
                                _ => passed,
                            }
                        };
                        // The caller's own name for what stays live, unless
                        // that is the shrunk array itself or a temporary: then
                        // the callee's parameter (§9.6).
                        let _ = named_param;
                        let usable = |n: &String| *n != what && !n.starts_with('<');
                        let livename = match &passed {
                            _ if orig.by_param => &orig.name,
                            Some(n) if usable(n) => n,
                            _ if usable(&x.name) && passed.is_none() => &x.name,
                            _ => &orig.name,
                        };
                        let ref_target = if unnamed { "it" } else { &what };
                        let section = if x.grow_only { " (§5.1)" } else { " (§5.2)" };
                        let msg = format!(
                            "cannot call {name}: it {shrink_verb}{what} while {livename} is still used, and {livename} may refer into {ref_target}{section}"
                        );
                        let evidence = match (x.live, x.shrunk) {
                            (Some(l), Some(sr)) => {
                                self.ast.vardefs[l]
                                    .ty
                                    .is_none_or(|t| self.ast.types[t].is_ref_or_slice())
                                    || self.holder_may_point_into(
                                        (l, sr),
                                        None,
                                        0,
                                        None,
                                        None,
                                        None,
                                    )
                            }
                            _ => true,
                        };
                        found.push((evidence, msg));
                    }
                }
            }
        }
        let pick = found
            .iter()
            .position(|f| f.0)
            .or((!found.is_empty()).then_some(0));
        if let Some(i) = pick {
            let msg = found.swap_remove(i).1;
            self.error_call(at, msg);
        }
    }

    /// The caller's variable passed for callee parameter `pname`, if the
    /// argument is a plain variable.
    fn passed_variable(&self, call: NodeId, spec: FnSpecId, pname: &str) -> Option<String> {
        let NodeKind::Call { args, .. } = &self.ast.nodes[call].kind else {
            return None;
        };
        let params = &self.ast.fnspecs[spec].params;
        let pi = params
            .iter()
            .position(|&p| self.ast.vardefs[p].name == pname)?;
        let mut arg = self.lent(*args.get(pi)?);
        // A field or a whole slice of a variable is that variable's.
        loop {
            match self.ast.nodes[arg].kind {
                NodeKind::Dot { obj, .. } => arg = obj,
                NodeKind::SliceExpr {
                    obj,
                    lo: None,
                    hi: None,
                    ..
                } => arg = obj,
                _ => break,
            }
        }
        let NodeKind::Ident { name, .. } = &self.ast.nodes[arg].kind else {
            return None;
        };
        Some(
            self.ast.nodes[arg]
                .vdef
                .map_or_else(|| name.clone(), |v| self.var_display(v)),
        )
    }

    fn map_callee_roots(
        &mut self,
        spec: FnSpecId,
        r: Option<VarDefId>,
        exact: bool,
        projected: bool,
        args: &[Roots],
        views: &[Roots],
    ) -> Roots {
        let Some(r_id) = r else {
            let mut one = Roots::default();
            one.set(None, exact, None, false);
            one.alts[0].projected = projected;
            return one;
        };

        let mut view = false;
        let p = self.class_param(spec, r_id, &mut view);
        if p >= 0 && (p as usize) < args.len() {
            let pu = p as usize;
            let base = if view {
                self.view_class_of(spec, pu)
            } else {
                let p_var = self.ast.fnspecs[spec].params[pu];
                self.ast.vardefs[p_var]
                    .ref_prov
                    .roots
                    .root(&self.ast.vardefs)
            };
            let Some(base_id) = base else {
                let mut one = Roots::default();
                one.set(Some(r_id), exact, None, false);
                one.alts[0].projected = projected;
                return one;
            };
            let mut m =
                self.project_class(r_id, base_id, if view { &views[pu] } else { &args[pu] });
            if !exact && !projected {
                m.weaken();
            }
            return m;
        }

        let mut one = Roots::default();
        one.set(Some(r_id), exact, None, false);
        one.alts[0].projected = projected;
        one
    }

    fn callee_storage(&mut self, spec: FnSpecId, r: Option<VarDefId>) -> Option<TypeId> {
        let r_id = r?;
        if let Some(base) = self.ast.vardefs[r_id].component_base {
            let si = self.get_struct_inst(base);
            let field = self.ast.vardefs[r_id].component_field as usize;
            let fty = self.ast.structinsts[si].ftypes[field].unwrap();
            return Some(self.load_type(fty));
        }
        let n_params = self.ast.fnspecs[spec].params.len();
        let n_args = self.ast.fnspecs[spec].arg_types.len();
        for p in 0..n_params.min(n_args) {
            let pt = self.ast.fnspecs[spec].arg_types[p];
            let param_var = self.ast.fnspecs[spec].params[p];
            if self.ast.vardefs[param_var]
                .ref_prov
                .roots
                .root(&self.ast.vardefs)
                == Some(r_id)
                && let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind
                && self.class_of(sub) == SizeClass::Resizable
            {
                return Some(self.load_type(sub));
            }
        }
        None
    }
}
