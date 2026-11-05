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
        self.apply_callee_stores(spec, argvals, at, Some(&mut origins));
        let classorigins = self.replay.classorigins.take().unwrap_or_default();
        self.replay = saved_replay;

        let Some(rec) = self.record_of(spec) else {
            return;
        };

        let ordered = !self.ast.fnspecs[spec].in_progress
            && !self.ast.fnspecs[spec].in_cycle
            && !self.ast.functions[self.ast.fnspecs[spec].sf].is_rec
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

        for (vd, balance) in &rec.shrink_externals {
            let storage = if let Some(base) = self.ast.vardefs[*vd].component_base {
                let si = self.get_struct_inst(base);
                let field = self.ast.vardefs[*vd].component_field as usize;
                self.ast.structinsts[si].ftypes[field].map(|ft| self.load_type(ft))
            } else {
                None
            };
            let mapped = self.map_class(spec, *vd, argvals);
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
            let root_name = self.ast.vardefs[h.root].name.clone();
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
                    };
                    for (p, path) in &order.kills {
                        self.process_arg_kill(
                            *p as i32,
                            path,
                            argnodes,
                            argvals,
                            storesbase,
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

            self.note_shrink_event(at, h.root, h.bound, &op, h.arr);
        }

        self.apply_callee_live_shrinks(at, spec, argvals, name);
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
}
