use crate::ast::*;

use super::state::*;

#[derive(Clone)]
struct Hit {
    root: VarDefId,
    bound: Option<TypeId>,
    arr: Option<TypeId>,
    growonly: bool,
    balance: ShrinkBalance,
    how: &'static str,
    order: Option<ShrinkOrder>,
    viaclass: bool,
}

struct CalleeShrinkArgs<'a> {
    how: &'static str,
    balance: ShrinkBalance,
    order: Option<ShrinkOrder>,
    classbound: bool,
    hits: &'a mut Vec<Hit>,
}

impl<'a> TypeCheck<'a> {
    pub fn apply_callee_shrinks(
        &mut self,
        at: NodeId,
        spec: FnSpecId,
        argvals: &[Val],
        name: &str,
        argnodes: &[Option<NodeId>],
    ) {
        let prev_kills = std::mem::take(&mut self.cur.kills);
        self.cur.kills = prev_kills
            .into_iter()
            .filter(|k| !self.call_may_write(spec, argvals, k))
            .collect();

        self.captured_shrink_lends(at, spec, argvals, name);
        let mut hits: Vec<Hit> = Vec::new();
        let storesbase = self.storeevents.len();
        let mut origins: Vec<isize> = Vec::new();
        let current = self.cur_real_frame().spec;
        let classbase = current.map_or(0, |s| self.ast.fnspecs[s].record.class_events.len());
        let mut kills_to_add: Vec<Kill> = Vec::new();
        let saved_replay = self.replay.clone();
        self.replay = Replay {
            origin: -1,
            classorigins: Some(Vec::new()),
            classbase,
        };
        // A callee's shrinks under what the caller holds are judged before
        // the stores the call makes (which come after them in the callee),
        // where the call's order is known: outside a recursive cycle.
        let has_live_shrinks = self
            .record_of(spec)
            .is_some_and(|r| !r.live_shrinks.is_empty());
        let replay_first = has_live_shrinks
            && !self.ast.fnspecs[spec].in_progress
            && !self.ast.fnspecs[spec].in_cycle
            && !self.fn_is_rec(self.ast.fnspecs[spec].sf)
            && !self.ast.fnspecs[spec].is_fun_val;
        if replay_first {
            self.apply_callee_live_shrinks(at, spec, argvals, name);
        }
        // A call of the function itself is judged, for the shrinks it
        // makes, against what holds what before its stores: its body
        // judges a store before a shrink where it makes them (§7.8).
        let self_call = self.cur_real_frame().sf == Some(self.ast.fnspecs[spec].sf);
        let mut before = Vec::new();
        if self_call {
            self.visible_vars(|tc, v| {
                let d = &tc.ast.vardefs[v];
                before.push((v, d.ref_prov.clone(), d.ref_root_known));
            });
        }
        self.apply_callee_stores(spec, argvals, at, Some(&mut origins));
        let mut after = Vec::new();
        let mut stashed = Vec::new();
        if self_call {
            for (v, p, k) in &before {
                let d = &mut self.ast.vardefs[*v];
                after.push((
                    *v,
                    std::mem::replace(&mut d.ref_prov, p.clone()),
                    d.ref_root_known,
                ));
                d.ref_root_known = *k;
            }
            stashed = self
                .storeevents
                .split_off(storesbase.min(self.storeevents.len()));
        }
        let classorigins = self.replay.classorigins.take().unwrap_or_default();
        self.replay = saved_replay;

        let Some(rec) = self.record_of(spec) else {
            self.restore_after_stores(after, stashed);
            return;
        };
        if rec.shrink_params.is_empty()
            && rec.shrink_param_bounds.is_empty()
            && rec.shrink_externals.is_empty()
            && rec.shrink_external_bounds.is_empty()
        {
            self.restore_after_stores(after, stashed);
            if !replay_first {
                self.apply_callee_live_shrinks(at, spec, argvals, name);
            }
            return;
        }
        let rec = rec.clone();

        let ordered = !rec.shrink_orders.is_empty()
            && !self.ast.fnspecs[spec].in_progress
            && !self.ast.fnspecs[spec].in_cycle
            && !self.fn_is_rec(self.ast.fnspecs[spec].sf)
            && !self.ast.fnspecs[spec].is_fun_val;

        let find_order = |rec: &FnRecord,
                          param: i32,
                          external: Option<VarDefId>,
                          bound: Option<TypeId>,
                          tc: &mut Self|
         -> Option<ShrinkOrder> {
            if !ordered {
                return None;
            }
            rec.shrink_orders
                .iter()
                .find(|o| {
                    o.param == param
                        && o.external == external
                        && match (o.bound, bound) {
                            (Some(ob), Some(b)) => tc.type_eq(ob, b),
                            (None, None) => true,
                            _ => false,
                        }
                })
                .cloned()
        };

        let n_types = self.ast.fnspecs[spec].arg_types.len();
        let n_params = self.ast.fnspecs[spec].params.len();

        for (i, arg_val) in argvals.iter().enumerate().take(n_types) {
            let vi = (n_params + i) as i32;
            if let Some(&(_, bal)) = rec.shrink_params.iter().find(|(k, _)| *k == vi) {
                let order = find_order(&rec, vi, None, None, self);
                self.collect_callee_shrink(
                    &arg_val.held.roots,
                    None,
                    CalleeShrinkArgs {
                        how: "shrinks",
                        balance: bal,
                        order,
                        classbound: false,
                        hits: &mut hits,
                    },
                );
            }
            let pt = self.ast.fnspecs[spec].arg_types[i];
            let recorded = rec
                .shrink_params
                .iter()
                .find(|(k, _)| *k == (i as i32))
                .copied();
            let Some((_, bal)) = recorded else { continue };
            if !is_ref_or_slice(&self.ast.types[pt]) {
                let roots = self.class_arg_roots(pt, arg_val);
                let order = find_order(&rec, i as i32, None, None, self);
                self.collect_callee_shrink(
                    &roots,
                    None,
                    CalleeShrinkArgs {
                        how: "shrinks",
                        balance: bal,
                        order,
                        classbound: false,
                        hits: &mut hits,
                    },
                );
                continue;
            }
            if arg_val.root(&self.ast.vardefs).is_none() {
                continue;
            }
            if let TypeKind::Ref { sub, .. } = self.ast.types[pt].kind
                && self.class_of(sub) == SizeClass::Resizable
            {
                let order = find_order(&rec, i as i32, None, None, self);
                let loaded = self.load_type(sub);
                self.collect_callee_shrink(
                    &arg_val.prov.roots,
                    Some(loaded),
                    CalleeShrinkArgs {
                        how: "shrinks",
                        balance: bal,
                        order,
                        classbound: false,
                        hits: &mut hits,
                    },
                );
            }
        }

        for b in &rec.shrink_param_bounds {
            if b.key >= (n_params as i32) {
                let p = (b.key as usize) - n_params;
                if p < argvals.len() {
                    let mut roots = argvals[p].held.roots.clone();
                    roots.weaken();
                    let order = find_order(&rec, b.key, None, b.ty, self);
                    self.collect_callee_shrink(
                        &roots,
                        b.ty,
                        CalleeShrinkArgs {
                            how: "may shrink",
                            balance: b.balance,
                            order,
                            classbound: true,
                            hits: &mut hits,
                        },
                    );
                }
                continue;
            }
            if (b.key as usize) >= argvals.len() {
                continue;
            }
            let pt = self.ast.fnspecs[spec].arg_types[b.key as usize];
            let mut roots = self.class_arg_roots(pt, &argvals[b.key as usize]);
            roots.weaken();

            let holder = if is_ref_or_slice(&self.ast.types[pt]) {
                self.holder_source(&argvals[b.key as usize].prov.roots)
            } else {
                None
            };
            let valid_holder = holder.filter(|&h| {
                self.ast.vardefs[h].ty.is_some()
                    && !self.ast.vardefs[h].is_global
                    && !is_ref_or_slice(&self.ast.types[self.ast.vardefs[h].ty.unwrap()])
            });

            let held = if valid_holder.is_some() {
                self.held_at(&argvals[b.key as usize].prov.roots, false)
            } else {
                Roots::default()
            };

            let own = self.cur_real_frame().spec;
            let ownclass = |tc: &Self, r: Option<VarDefId>| {
                own.is_some_and(|s| {
                    tc.is_class_root(r) && tc.ast.fnspecs[s].class_roots.contains(&r.unwrap())
                })
            };

            if !held.none()
                && !held.unknown
                && held.all(|a| {
                    if a.exact {
                        a.root.is_some_and(|r| {
                            self.ast.vardefs[r]
                                .ty
                                .is_some_and(|rt| !is_ref_or_slice(&self.ast.types[rt]))
                        })
                    } else {
                        ownclass(self, a.root) || a.root == valid_holder
                    }
                })
            {
                roots.clear();
                for mut a in held.alts {
                    a.from = None;
                    a.classread = false;
                    if !a.exact && ownclass(self, a.root) {
                        roots.add_alt(a);
                        continue;
                    }
                    if a.root == valid_holder && !a.exact {
                        if let Some(b_ty) = b.ty {
                            let holder_ty =
                                self.load_type(self.ast.vardefs[valid_holder.unwrap()].ty.unwrap());
                            if !self.may_hold_value_of(holder_ty, b_ty) {
                                continue;
                            }
                        }
                        a.exact = true;
                    }
                    if let Some(r) = a.root
                        && let Some(r_ty) = self.ast.vardefs[r].ty
                    {
                        let rt = self.load_type(r_ty);
                        let mut reached = Vec::new();
                        self.reached_through_refs(rt, &mut reached);
                        let leads = b.ty.is_some_and(|b_ty| {
                            reached.iter().any(|&t| self.may_hold_value_of(t, b_ty))
                        });
                        if !leads && b.ty.is_some_and(|b_ty| !self.may_hold_value_of(rt, b_ty)) {
                            continue;
                        }
                        a.exact = !leads && b.ty.is_some_and(|b_ty| self.can_contain(rt, b_ty));
                        roots.add_alt(a);
                    }
                }
            }
            let order = find_order(&rec, b.key, None, b.ty, self);
            self.collect_callee_shrink(
                &roots,
                b.ty,
                CalleeShrinkArgs {
                    how: "may shrink",
                    balance: b.balance,
                    order,
                    classbound: true,
                    hits: &mut hits,
                },
            );
        }

        let mut own_captures: Vec<VarDefId> = Vec::new();
        for (vd, balance) in &rec.shrink_externals {
            let storage = if let Some(base) = self.ast.vardefs[*vd].component_base {
                let si = self.get_struct_inst(base);
                let field = self.ast.vardefs[*vd].component_field as usize;
                self.ast.structinsts[si].ftypes[field].map(|ft| self.load_type(ft))
            } else {
                None
            };
            // A variable the running function reaches itself (an outer one it
            // captures too) is the one shrunk, not a parameter's class (§9.7).
            let own = self.frames.last().is_some_and(|f| {
                f.sf.is_some()
                    && self.ast.vardefs[*vd].ty.is_some()
                    && !self.ast.vardefs[*vd].is_global
                    && self.ast.vardefs[*vd].owner_spec != f.spec
                    && self.depth(Some(*vd)) <= f.scopebase as i32
            });
            let mapped = if own {
                let mut r = Roots::default();
                r.set(Some(*vd), true, None, false);
                r
            } else {
                self.map_class(spec, *vd, argvals)
            };
            if own {
                own_captures.push(*vd);
            }
            let order = find_order(&rec, -1, Some(*vd), None, self);
            self.collect_callee_shrink(
                &mapped,
                storage,
                CalleeShrinkArgs {
                    how: "shrinks",
                    balance: *balance,
                    order,
                    classbound: false,
                    hits: &mut hits,
                },
            );
        }

        for b in &rec.shrink_external_bounds {
            let mut one = self.map_class(spec, b.key, argvals);
            one.weaken();
            let order = find_order(&rec, -1, Some(b.key), b.ty, self);
            self.collect_callee_shrink(
                &one,
                b.ty,
                CalleeShrinkArgs {
                    how: "may shrink",
                    balance: b.balance,
                    order,
                    classbound: false,
                    hits: &mut hits,
                },
            );
        }

        let hits_clone = hits.clone();
        for h in hits {
            let judged = if h.growonly || h.balance == ShrinkBalance::Unbalanced {
                ShrinkBalance::Unbalanced
            } else {
                let mut bal = h.balance;
                for u in &hits_clone {
                    // A capture the callee shrinks is disjoint from its
                    // parameters' targets (§9.7).
                    if own_captures.contains(&u.root) != own_captures.contains(&h.root) {
                        continue;
                    }
                    if u.growonly
                        || self.may_alias_roots(
                            Some(h.root),
                            h.bound.is_none(),
                            Some(u.root),
                            u.bound.is_none(),
                        ) == Alias::No
                    {
                        continue;
                    }
                    if u.balance == ShrinkBalance::Unbalanced {
                        bal = ShrinkBalance::Unbalanced;
                        break;
                    }
                    bal = bal.max(u.balance);
                }
                bal
            };

            let what = format!("call {name}, which {}", h.how);
            let root_name = self.cap_storage_name(h.root);
            let op = format!("{what} {root_name}");

            if h.growonly {
                let saved_callorder = self.callorder.clone();
                let saved_kills_len = self.cur.kills.len();

                if let Some(order) = &h.order {
                    self.callorder = CallOrder {
                        base: storesbase,
                        origins: Some(origins.clone()),
                        before: order.before,
                        classorigins: Some(classorigins.clone()),
                        classbase,
                        skip: order.skip.clone(),
                    };
                    // The callee empties these after the stores it made
                    // before the shrink: the kill follows those (§5.1).
                    let kill_at = storesbase
                        + origins
                            .iter()
                            .rposition(|&o| {
                                o >= 0
                                    && (o as usize) < order.before
                                    && !order.skip.contains(&(o as usize))
                            })
                            .map_or(0, |i| i + 1);
                    for (p, path) in &order.kills {
                        self.process_arg_kill(
                            *p as i32,
                            path,
                            argnodes,
                            argvals,
                            kill_at,
                            &mut kills_to_add,
                        );
                    }
                    self.cur.kills.append(&mut kills_to_add);
                }

                self.grow_only_shrink_at(
                    at,
                    &what,
                    h.root,
                    super::builtins_kill::GrowShrinkTarget {
                        what: &root_name,
                        bound: h.bound,
                        arr: h.arr,
                        viaclass: h.viaclass,
                    },
                );
                self.callorder = saved_callorder;
                self.cur.kills.truncate(saved_kills_len);
            } else if judged == ShrinkBalance::Unbalanced {
                self.shrink_grow_shrink(
                    at,
                    &op,
                    h.root,
                    &root_name,
                    h.bound,
                    ShrinkBalance::Unbalanced,
                );
            } else {
                self.note_shrink(h.root, h.bound, judged);
            }

            self.note_shrink_event(
                at,
                h.root,
                h.bound,
                &op,
                h.arr,
                judged == ShrinkBalance::Unbalanced,
            );
        }

        self.restore_after_stores(after, stashed);
        if !replay_first {
            self.apply_callee_live_shrinks(at, spec, argvals, name);
        }
    }

    fn restore_after_stores(
        &mut self,
        after: Vec<(VarDefId, Prov, bool)>,
        stashed: Vec<StoreEvent>,
    ) {
        for (v, p, k) in after {
            self.ast.vardefs[v].ref_prov = p;
            self.ast.vardefs[v].ref_root_known = k;
        }
        self.storeevents.extend(stashed);
    }

    fn process_arg_kill(
        &mut self,
        p: i32,
        path: &str,
        argnodes: &[Option<NodeId>],
        argvals: &[Val],
        storesbase: usize,
        kills_out: &mut Vec<Kill>,
    ) {
        if p < 0 {
            return;
        }
        let pu = p as usize;
        if pu >= argnodes.len() || pu >= argvals.len() {
            return;
        }
        let v = &argvals[pu];
        if !v.exact() {
            return;
        }
        let Some(x) = v.root(&self.ast.vardefs) else {
            return;
        };
        if self.ast.vardefs[x].is_global || self.is_temp(Some(x)) || self.ast.vardefs[x].captured {
            return;
        }
        let Some(mut n) = argnodes[pu] else { return };
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            n = expr;
        }
        let mut base = None;
        let mut bpath = String::new();
        if !self.kill_path(n, &mut base, &mut bpath) {
            return;
        }
        let Some(base_id) = base else { return };
        let base_def = &self.ast.vardefs[base_id];
        let ok = if let Some(bty) = base_def.ty {
            if is_ref_or_slice(&self.ast.types[bty]) {
                base_def.ref_prov.roots.exact()
                    && base_def.ref_prov.roots.root(&self.ast.vardefs) == Some(x)
            } else {
                base_id == x
            }
        } else {
            base_id == x
        };
        if !ok {
            return;
        }
        kills_out.push(Kill {
            container: Some(x),
            base: Some(base_id),
            path: format!("{bpath}{path}"),
            at: storesbase,
            dirty: None,
        });
    }

    fn collect_callee_shrink(
        &mut self,
        roots: &Roots,
        arr: Option<TypeId>,
        args: CalleeShrinkArgs<'_>,
    ) {
        let CalleeShrinkArgs {
            how,
            balance,
            order,
            classbound,
            hits,
        } = args;

        let growonly = if let Some(a) = arr {
            self.grow_only_tail(a)
        } else if let Some(r) = roots.root(&self.ast.vardefs) {
            self.is_grow_only_root_var(r)
        } else {
            false
        };

        let targets = self.shrink_targets(roots, arr, false, classbound && growonly);

        for t in targets {
            let Some(r) = t.root else { continue };
            let root_exact = roots.exact() && roots.root(&self.ast.vardefs) == Some(r);
            hits.push(Hit {
                root: r,
                bound: if t.bound { arr } else { None },
                arr,
                growonly,
                balance: if growonly {
                    ShrinkBalance::Unbalanced
                } else {
                    balance
                },
                how: if root_exact { how } else { "may shrink" },
                order: order.clone(),
                viaclass: t.viaclass,
            });
        }
    }

    /// A call of a function that shrinks a variable it captures is an excl
    /// use of that variable (§7.5, §9.7): an argument viewing it is lent for
    /// the whole call beside the shrink (§9.6).
    fn captured_shrink_lends(&mut self, at: NodeId, spec: FnSpecId, argvals: &[Val], name: &str) {
        let sf = self.ast.fnspecs[spec].sf;
        if !self.ast.functions[sf].is_nested {
            return;
        }
        let shrunk: Vec<VarDefId> = self.ast.fnspecs[spec]
            .record
            .shrink_externals
            .iter()
            .map(|e| e.0)
            .filter(|&v| !self.ast.vardefs[v].is_global && !self.is_class_root(Some(v)))
            .collect();
        if shrunk.is_empty() {
            return;
        }
        // What the function reaches through its other captures may be the
        // storage it takes exclusively (§9.6, §9.7).
        // (A handler's operation reaches its own storage by design.)
        let mut named = Vec::new();
        if !self.ast.functions[sf].qname.starts_with("__honk_op_") {
            self.named_outside(spec, &mut named);
        }
        for &x in &shrunk {
            for &g in &named {
                let Some(gt) = self.ast.vardefs[g].ty else {
                    continue;
                };
                let gd = &self.ast.vardefs[g];
                // (The cheap tests first: they decide most pairs.)
                if g == x
                    || gd.is_param
                    || !self.ast.types[gt].is_ref_or_slice()
                    || !gd.ref_prov.roots.any(|a| a.root == Some(x))
                {
                    continue;
                }
                // (Nor an instance's storage, a `with` region's own, which
                // a handler's lend binds under the lent array's name.)
                let storage = gd.name.starts_with("__i")
                    || gd.name == self.ast.vardefs[x].name
                    || self
                        .ast
                        .surface
                        .local_display
                        .contains_key(&(gd.line, gd.name.clone()));
                if storage {
                    continue;
                }
                let (gn, xn) = (self.var_display(g), self.var_display(x));
                let callee = name.split("__with").next().unwrap_or(name).to_string();
                let l = self.callee_name_at(at);
                self.error_line(l, format!("cannot call {callee}: it shrinks {xn} while {gn} is still used, and {gn} may refer into {xn} (§9.6)"));
            }
        }
        for x in shrunk {
            for (i, a) in argvals.iter().enumerate() {
                let Some(&pt) = self.ast.fnspecs[spec].arg_types.get(i) else {
                    continue;
                };
                if !self.ast.types[pt].is_ref_or_slice() {
                    continue;
                }
                if a.prov.roots.alts.iter().any(|r| r.root == Some(x))
                    && let Some(&p) = self.ast.fnspecs[spec].params.get(i)
                {
                    let (pn, xn) = (self.ast.vardefs[p].name.clone(), self.var_display(x));
                    let callee = name.split("__with").next().unwrap_or(name).to_string();
                    self.error(
                        at,
                        format!("cannot call {callee}: it shrinks {xn} while {pn} is still used, and {pn} may refer into {xn} (§9.6)"),
                    );
                }
            }
        }
    }

    /// How the function running names storage `r` a callee shrinks: an instance's storage it reaches through the bare
    /// capability its row names is that capability's (`Store.g`), else as
    /// the instance's `with` names it.
    fn cap_storage_name(&self, r: VarDefId) -> String {
        let shown = self.var_display(r);
        let Some((inst, rest)) = shown.split_once('.') else {
            return shown;
        };
        let Some(cap) = self.ast.surface.inst_caps.get(inst) else {
            return shown;
        };
        let Some(sf) = self.cur_real_frame().sf else {
            return shown;
        };
        let fname = &self.ast.functions[sf].name;
        let fname = fname.split("__").next().unwrap_or(fname);
        match self.ast.surface.bare_rows.get(fname) {
            Some(caps) if caps.contains(cap) => format!("{cap}.{rest}"),
            _ => shown,
        }
    }
}
