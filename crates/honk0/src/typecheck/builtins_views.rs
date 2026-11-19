use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn note_shrink_order(&mut self, root: VarDefId, bound: Option<TypeId>) {
        let Some(current) = self.cur_real_frame().spec else {
            return;
        };
        self.note_root_event(
            root,
            |tc, s, i| {
                tc.record_shrink_order_entry(s, i, None, bound, current);
            },
            |tc, s| {
                tc.record_shrink_order_entry(s, -1, Some(root), bound, current);
            },
        );
    }

    fn record_shrink_order_entry(
        &mut self,
        s: FnSpecId,
        param: i32,
        external: Option<VarDefId>,
        bound: Option<TypeId>,
        current: FnSpecId,
    ) {
        let is_known = s == current
            && !self.ast.fnspecs[s].is_fun_val
            && !self.ast.fnspecs[s].in_cycle
            && !self.ast.functions[self.ast.fnspecs[s].sf].is_rec;

        let mut before = if is_known {
            self.ast.fnspecs[s].record.class_events.len()
        } else {
            usize::MAX
        };
        // A store a callee made after its shrink, or on no path to it, is
        // not before this one.
        let mut later = Vec::new();
        if is_known && let Some(os) = &self.callorder.classorigins {
            let mut b = self.callorder.classbase;
            for (k, &origin) in os.iter().enumerate() {
                if origin < 0 || !self.callorder.after(origin as usize) {
                    b = b.max(self.callorder.classbase + k + 1);
                } else {
                    later.push(self.callorder.classbase + k);
                }
            }
            if before <= self.callorder.classbase + os.len() {
                before = before.min(b);
            }
        }
        let mut skip = Vec::new();
        if is_known && before != usize::MAX {
            for m in 0..before {
                let hidden = later.contains(&m)
                    || self
                        .holder_flow
                        .class_hits
                        .get(&(s, m))
                        .is_some_and(|hits| {
                            hits.iter()
                                .all(|&i| self.store_hidden(i) || self.stored_later(i))
                        });
                if hidden {
                    skip.push(m);
                }
            }
        }

        let mut kills = Vec::new();
        if is_known {
            let n_params = self.ast.fnspecs[s].params.len();
            let n_args = self.ast.fnspecs[s].arg_types.len();
            for p in 0..n_params.min(n_args) {
                if !is_plain_ref(&self.ast.types[self.ast.fnspecs[s].arg_types[p]]) {
                    continue;
                }
                let param_var = self.ast.fnspecs[s].params[p];
                let ref_root = self.ref_root_of(param_var);
                for k in &self.cur.kills {
                    if k.base == Some(param_var) && k.container == ref_root {
                        kills.push((p, k.path.clone()));
                    }
                }
            }
        }

        let items: Vec<(usize, i32, Option<VarDefId>, Option<TypeId>)> = self.ast.fnspecs[s]
            .record
            .shrink_orders
            .iter()
            .enumerate()
            .map(|(idx, e)| (idx, e.param, e.external, e.bound))
            .collect();
        for (idx, p, ext, b) in items {
            if p == param
                && ext == external
                && b.is_some() == bound.is_some()
                && (bound.is_none() || self.type_eq(b.unwrap(), bound.unwrap()))
            {
                let e = &mut self.ast.fnspecs[s].record.shrink_orders[idx];
                // Before either shrink on some path: before the pair.
                let merged = e.before.max(before);
                let ahead = |m: usize, b: usize, sk: &[usize]| m < b && !sk.contains(&m);
                let mut maybe: Vec<usize> = e.skip.iter().chain(&skip).copied().collect();
                if merged != usize::MAX {
                    maybe.extend(e.before.min(before)..merged);
                }
                maybe.sort_unstable();
                maybe.dedup();
                maybe.retain(|&m| !ahead(m, e.before, &e.skip) && !ahead(m, before, &skip));
                e.skip = maybe;
                e.before = merged;
                e.kills.retain(|k| kills.contains(k));
                return;
            }
        }

        self.ast.fnspecs[s].record.shrink_orders.push(ShrinkOrder {
            param,
            external,
            bound,
            before,
            skip,
            kills,
        });
    }

    pub fn shrink_grow_shrink(
        &mut self,
        at: NodeId,
        op: &str,
        root: VarDefId,
        what: &str,
        bound: Option<TypeId>,
        balance: ShrinkBalance,
    ) {
        self.check_shrink_holders(at, op, root, what, bound);
        let prefix = format!("cannot {op}");
        self.note_live_views(at, &prefix, root, what, false, bound);
        self.note_shrink(root, bound, balance);
    }

    pub fn resizes_to_mark(&mut self, call: NodeId, recv: NodeId, len: NodeId) -> bool {
        let ident_info = match &self.ast.nodes[len].kind {
            NodeKind::Ident { name, ns } => Some((name.clone(), ns.clone())),
            _ => None,
        };
        let m = self.ast.nodes[len].vdef.or_else(|| {
            let (name, ns) = ident_info?;
            self.lookup_var(&name, &ns, None)
        });
        let Some(m_id) = m else { return false };
        let m_def = &self.ast.vardefs[m_id];
        let Some(mark_of) = m_def.mark_of else {
            return false;
        };
        if m_def.is_var || m_def.ref_write.is_some() {
            return false;
        }
        let Some(spec) = self.cur_real_frame().spec else {
            return false;
        };
        // A `var` reference is rebindable, so it is never the path of a
        // shrink back (§5.2): `same_path` refuses it.
        if m_def.owner_spec != Some(spec) || !self.same_path(mark_of, recv) {
            return false;
        }
        if self.ast.vardefs[m_id].mark_use.is_none() {
            self.ast.vardefs[m_id].mark_use = Some(len);
            self.ast.vardefs[m_id].mark_call = Some(call);
        }
        true
    }

    /// Whether `n` is a variable that is neither `var` nor a reference,
    /// or a value field of one: nothing can rebind a reference slot in it.
    fn fixed_holder(&self, n: NodeId) -> bool {
        let node = &self.ast.nodes[n];
        if node
            .expr_type
            .is_none_or(|t| is_ref_or_slice(&self.ast.types[t]))
        {
            return false;
        }
        match node.kind {
            NodeKind::Dot { obj, .. } => node.field_idx >= 0 && self.fixed_holder(obj),
            NodeKind::Ident { .. } => node.vdef.is_some_and(|v| {
                let d = &self.ast.vardefs[v];
                !d.is_var && d.ty.is_some_and(|t| !is_ref_or_slice(&self.ast.types[t]))
            }),
            _ => false,
        }
    }

    pub fn same_path(&self, a: NodeId, b: NodeId) -> bool {
        let is_dot_a = matches!(self.ast.nodes[a].kind, NodeKind::Dot { .. });
        let is_dot_b = matches!(self.ast.nodes[b].kind, NodeKind::Dot { .. });
        if is_dot_a || is_dot_b {
            // A reference field is an immutable step only where its holder
            // cannot rebind it: a path of value fields from a variable that
            // is no `var` and no reference (§5.2 rule 1, §7.1).
            let field_ok = |id: NodeId| -> bool {
                let node = &self.ast.nodes[id];
                node.field_idx >= 0 && node.expr_type.is_some_and(|et| {
                    !is_ref_or_slice(&self.ast.types[et])
                        || matches!(node.kind, NodeKind::Dot { obj, .. } if self.fixed_holder(obj))
                })
            };
            if !field_ok(a) || !field_ok(b) {
                return false;
            }
            let (
                NodeKind::Dot {
                    obj: obj_a,
                    name: name_a,
                    ..
                },
                NodeKind::Dot {
                    obj: obj_b,
                    name: name_b,
                    ..
                },
            ) = (&self.ast.nodes[a].kind, &self.ast.nodes[b].kind)
            else {
                return false;
            };
            if self.ast.nodes[a].field_idx != self.ast.nodes[b].field_idx || name_a != name_b {
                return false;
            }
            return self.same_path(*obj_a, *obj_b);
        }

        let (Some(va), Some(vb)) = (self.ast.nodes[a].vdef, self.ast.nodes[b].vdef) else {
            return false;
        };
        if va != vb {
            return false;
        }
        let vdef = &self.ast.vardefs[va];
        let Some(ty) = vdef.ty else { return false };
        !(vdef.is_var && is_ref_or_slice(&self.ast.types[ty]))
    }

    pub fn shrink_targets(
        &mut self,
        roots: &Roots,
        arr: Option<TypeId>,
        slots: bool,
        classbound: bool,
    ) -> Vec<ShrinkTarget> {
        let mut out: Vec<ShrinkTarget> = Vec::new();
        let own_spec = if classbound {
            self.cur_real_frame().spec
        } else {
            None
        };
        for a in &roots.alts {
            let root = a.root;
            if a.exact {
                if let Some(r) = root {
                    Self::add_shrink_target(&mut out, Some(r), false, false);
                }
                continue;
            }
            let Some(arr_ty) = arr else {
                if let Some(r) = root {
                    Self::add_shrink_target(&mut out, Some(r), true, false);
                }
                continue;
            };
            let behind = own_spec.is_some_and(|spec| {
                self.is_class_root(root)
                    && (a.from.is_none() || a.from == root)
                    && self.ast.fnspecs[spec].class_roots.contains(&root.unwrap())
            });
            let depth = self.depth(root);
            let cands = self.root_candidates(arr_ty, depth, false, true, slots);
            if let Some(r) = root {
                let isbound = !self.is_temp(Some(r))
                    && !cands.alts.iter().any(|c| c.root == Some(r) && c.exact);
                Self::add_shrink_target(&mut out, Some(r), isbound, false);
            }
            for c in &cands.alts {
                // An inexact excl borrow's candidates are locals and caller
                // parameter pointees (§5.1). An instance's storage is
                // neither: only its `excl` members shrink it (§9.6), and
                // callers get its members' results, never `excl`. (A
                // `with` region's instance keeps its storage in locals.)
                let instance = c
                    .root
                    .is_some_and(|r| self.ast.vardefs[r].name.starts_with("__i"));
                if c.root.is_some() && c.root != root && !instance {
                    Self::add_shrink_target(&mut out, c.root, !c.exact, behind);
                }
            }
        }
        out
    }

    fn add_shrink_target(
        out: &mut Vec<ShrinkTarget>,
        r: Option<VarDefId>,
        bound: bool,
        viaclass: bool,
    ) {
        for t in out.iter_mut() {
            if t.root == r {
                t.bound = t.bound && bound;
                t.viaclass = t.viaclass && viaclass;
                return;
            }
        }
        out.push(ShrinkTarget {
            root: r,
            bound,
            viaclass,
        });
    }

    pub fn target_str(&self, t: &ShrinkTarget) -> String {
        let Some(root) = t.root else {
            return String::new();
        };
        let name = &self.ast.vardefs[root].name;
        if !t.bound {
            return name.clone();
        }
        if self.ast.vardefs[root].ty.is_none() {
            format!("the caller's storage behind {name}")
        } else {
            format!("what {name}'s references lead to")
        }
    }

    pub fn shrink_through(
        &mut self,
        at: NodeId,
        verb: &str,
        recv: &str,
        roots: &Roots,
        arr: TypeId,
        balance: ShrinkBalance,
    ) {
        let root = roots.root(&self.ast.vardefs);
        let growonly = self.grow_only_tail(arr);
        for t in self.shrink_targets(roots, Some(arr), false, growonly) {
            let bound = if t.bound { Some(arr) } else { None };
            let r_name = self.var_display(t.root.unwrap());
            if growonly {
                let what = if t.root == root && self.shrink_by_path {
                    recv.to_string()
                } else if t.root == root {
                    r_name.clone()
                } else {
                    format!("{r_name} (which {recv} may point at)")
                };
                self.grow_only_shrink_at(
                    at,
                    verb,
                    t.root.unwrap(),
                    super::builtins_kill::GrowShrinkTarget {
                        what: &what,
                        bound,
                        arr: Some(arr),
                        viaclass: t.viaclass,
                    },
                );
            } else {
                let what = if t.root == root {
                    recv.to_string()
                } else {
                    format!("{r_name}, which {recv} may point at")
                };
                let op = format!("{verb} {recv}");
                self.shrink_grow_shrink(at, &op, t.root.unwrap(), &what, bound, balance);
            }
            if let Some(r) = t.root {
                let op = format!("{verb} {recv}");
                self.note_shrink_event(
                    at,
                    r,
                    bound,
                    &op,
                    Some(arr),
                    growonly || balance == ShrinkBalance::Unbalanced,
                );
            }
        }
    }

    pub fn callers_judge(&self, r: Option<VarDefId>, root: VarDefId) -> bool {
        let Some(r_id) = r else { return false };
        r_id != root
            && !self.is_temp(Some(r_id))
            && (self.is_class_root(Some(r_id)) || self.is_class_root(Some(root)))
    }
}
