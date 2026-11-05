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

        let n_live = record.live_shrinks.len();
        for k in 0..n_live {
            let orig = record.live_shrinks[k].clone();
            let livename = orig.name.clone();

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
                    if ls.live != orig.live && self.is_class_root(ls.live) {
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

                        let what = if unnamed {
                            let s_name = x
                                .shrunk
                                .map_or("".to_string(), |s| self.ast.vardefs[s].name.clone());
                            format!("an array {s_name} leads to")
                        } else {
                            arr.map_or("".to_string(), |a| self.ast.vardefs[a].name.clone())
                        };

                        let shrink_verb = if x.bound.is_some() || !shrunk.exact() {
                            "may shrink "
                        } else {
                            "shrinks "
                        };
                        let ref_target = if unnamed { "it" } else { &what };
                        let section = if x.grow_only { " (§5.1)" } else { " (§5.2)" };
                        self.error(at, format!(
                            "cannot call {name}: it {shrink_verb}{what} while {livename} is still used, and {livename} may refer into {ref_target}{section}"
                        ));
                    }
                }
            }
        }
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
