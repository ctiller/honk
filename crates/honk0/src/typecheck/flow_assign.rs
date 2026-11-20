use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_assign(&mut self, a: NodeId) {
        self.check_assign_body(a);
        // Assigning a value holding a resizable array whole releases its
        // elements, a shrink its right must allow (§4.4, §5.2, §9.6).
        if let NodeKind::Assign {
            op: TType::Assign,
            lhs,
            ..
        } = self.ast.nodes[a].kind
            && self.ast.nodes[lhs]
                .expr_type
                .is_some_and(|t| self.holds_resizable_inline(t))
        {
            self.check_shrink_right(lhs, lhs);
        }
    }

    fn check_assign_body(&mut self, a: NodeId) {
        let (mut op, lhs, mut rhs) = match &self.ast.nodes[a].kind {
            NodeKind::Assign { op, lhs, rhs } => (*op, *lhs, *rhs),
            _ => unreachable!(),
        };
        if let NodeKind::Ident { name, ns } = self.ast.nodes[rhs].kind.clone() {
            let r = self.lookup_var(&name, &ns, None);
            if let Some(r_id) = r
                && self.ast.vardefs[r_id].result_temp
                && self.ast.vardefs[r_id].ty.is_some()
            {
                let t = self.ast.vardefs[r_id].ty.unwrap();
                if self.is_plain_ref(t) {
                    let sub = match self.ast.types[t].kind {
                        TypeKind::Ref { sub, .. } => sub,
                        _ => unreachable!(),
                    };
                    if self.class_of(sub) != SizeClass::Fixed {
                        let pos = name.find('#').map_or(0, |p| p + 1);
                        self.error(a, format!(
                                "result {} of the call is a reference to a value that is not fixed-size, which is not copied implicitly (§4.1): bind it with `let`, and assign a copy(...) of it",
                                &name[pos..]
                            ));
                    }
                }
                if !self.is_ref_or_slice(t) && self.class_of(t) != SizeClass::Fixed {
                    let rhs_line = self.ast.nodes[rhs].line;
                    let copy_id = self.ast.new_node(
                        NodeKind::Ident {
                            name: "copy".to_string(),
                            ns: String::new(),
                        },
                        rhs_line,
                    );
                    let cp = self.ast.new_node(
                        NodeKind::Call {
                            callee: copy_id,
                            tyargs: Vec::new(),
                            args: vec![rhs],
                            trailing: None,
                        },
                        rhs_line,
                    );
                    rhs = cp;
                    if let NodeKind::Assign { rhs: a_rhs, .. } = &mut self.ast.nodes[a].kind {
                        *a_rhs = cp;
                    }
                }
            }
        }

        self.flex_assign_lhs = (op == TType::Assign).then_some(lhs);
        let mut lv = self.check_lvalue(lhs);
        self.flex_assign_lhs = None;
        let target_ty = if let Some(vd) = lv.var {
            self.ast.vardefs[vd].ty
        } else {
            lv.ty
        };
        if op == TType::DotAssign
            && target_ty.is_none_or(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            && self.in_generic_body()
        {
            op = TType::Assign;
            if let NodeKind::Assign { op: a_op, .. } = &mut self.ast.nodes[a].kind {
                *a_op = TType::Assign;
            }
        }

        let mut held = lv.clone();
        let throughref = op != TType::DotAssign && held.ty.is_some_and(|t| self.is_plain_ref(t));
        if throughref {
            self.deref_lvalue(&mut held, lhs);
        }

        let owns = |tc: &mut Self, t: Option<TypeId>| -> bool {
            let Some(t) = t else {
                return false;
            };
            if matches!(tc.ast.types[t].kind, TypeKind::Slice { .. }) {
                return false;
            }
            match tc.ast.types[t].kind {
                TypeKind::Ref { sub, .. } => tc.class_of(sub) == SizeClass::Resizable,
                _ => true,
            }
        };
        let mut curr = lhs;
        let mut is_infields = false;
        loop {
            match self.ast.nodes[curr].kind.clone() {
                NodeKind::Dot { obj, .. } => {
                    curr = obj;
                    let curr_et = self.ast.nodes[curr].expr_type;
                    if !matches!(self.ast.nodes[curr].kind, NodeKind::Ident { .. })
                        && !owns(self, curr_et)
                    {
                        is_infields = false;
                        break;
                    }
                }
                NodeKind::Ident { .. } => {
                    if let Some(vdef) = self.ast.nodes[curr].vdef
                        && owns(self, self.ast.vardefs[vdef].ty)
                    {
                        is_infields = true;
                    }
                    break;
                }
                _ => break,
            }
        }

        if throughref || !is_infields {
            let held_ty = held.ty.unwrap();
            let ref_ty = self.ast.ref_to(held_ty, self.ast.nodes[a].line, false);
            let loc = Val {
                ty: Some(ref_ty),
                prov: held.prov.clone(),
                ..Default::default()
            };
            self.nodevals.insert(lhs, loc);
        } else {
            self.nodevals.remove(&lhs);
        }

        if op == TType::DotAssign {
            self.excl_param_escape(a);
            self.check_rebind(a, &mut lv);
            return;
        }

        if lv.isvarint {
            self.error(a, "varint fields are written only at construction (§3.6)");
        }
        if let Some(lv_ty) = lv.ty
            && let TypeKind::Ref { len_storage, .. } = self.ast.types[lv_ty].kind
            && len_storage == Some(IntStorage::Varint)
        {
            self.error(
                a,
                "varint-width relative references are written only at construction",
            );
        }

        if lv.ty.is_some_and(|lt| self.is_plain_ref(lt)) {
            if op == TType::Assign {
                self.pointee_assign(a, &mut lv, &held);
            } else {
                let sub = match self.ast.types[lv.ty.unwrap()].kind {
                    TypeKind::Ref { sub, .. } => sub,
                    _ => unreachable!(),
                };
                let writable = self.pointee_writable(&mut lv, a);
                self.compound_assign(a, sub, writable);
            }
            self.ast.nodes[a].pointee = true;
            return;
        }

        if lv.ty.is_some_and(|lt| self.is_optional(lt)) {
            self.error(
                a,
                "optional value must be narrowed before writing through it, or rebound with .=",
            );
        }

        if op != TType::Assign {
            self.no_copy_write(a, &lv);
            self.no_let_assign(a, &lv);
            let writable = self.whole_writable(&lv);
            self.compound_assign(a, lv.ty.unwrap(), writable);
            if let Some(vd) = lv.var {
                self.require_assigned(vd, a);
            }
            return;
        }

        let target = if let Some(vd) = lv.var {
            self.ast.vardefs[vd].ty.unwrap()
        } else {
            lv.ty.unwrap()
        };
        if self.pending_locals.remove(&target) {
            // `var x;` takes the type of the first value assigned (§4.4).
            let checked = self.check_v(rhs, None);
            let av = self.decay_ref(&checked);
            let Some(nt) = self.natural_type(&av) else {
                self.error(rhs, "cannot infer the type of this variable from this value: annotate its declaration");
            };
            let (line, did) = (
                self.ast.types[target].line,
                self.ast.types[target].detail_id,
            );
            self.ast.types[target] = self.ast.types[nt].clone();
            self.ast.types[target].line = line;
            self.ast.types[target].detail_id = did;
            if Self::unconstrained_int(&av)
                && self.type_eq(nt, self.ast.int_types[IntStorage::I64 as usize])
            {
                self.flex_locals.insert(target, (Vec::new(), None));
            }
        }
        let is_assigned = lv.var.is_some_and(|v| self.ast.vardefs[v].assigned);
        if lv.var.is_some() && !is_assigned {
            // First assignment of an uninitialized local constructs it.
        } else {
            self.no_copy_write(a, &lv);
            self.no_let_assign(a, &lv);
            if !self.whole_writable(&lv) {
                self.error(
                    a,
                    "cannot assign through this path (const, or a read-only instantiation, §9.5)",
                );
            }
            self.assignable_class_check(target, a);
        }

        if self.is_pending_array(Some(target)) {
            let checked = self.check_v(rhs, None);
            let av = self.decay_ref(&checked);
            let elem = self.pending_elem_from_seq(&av, a);
            let line = self.ast.nodes[a].line;
            self.complete_pending(target, elem, line);
        }

        let mut built = Roots::default();
        let mut arr = self.resizable_array_in(target);
        if arr.is_some() && (lv.var.is_none() || is_assigned) {
            if let Some(vd) = lv.var {
                built.set(Some(vd), true, None, false);
            } else {
                built = lv.prov.roots.clone();
            }
            if arr.is_some_and(|at| self.ast.types[at].is_array_kind(ArrayKind::Grow)) {
                self.grow_only_assign_known(a, &built, arr == Some(target));
            }
        } else {
            arr = None;
        }

        let killat = self.storeevents.len();
        let dest = Dest::from_roots(
            lv.prov.roots.clone(),
            lv.var.is_some() && self.is_ref_or_slice(target),
            lv.prov.reached,
        );
        let saved_store_path = self.set_store_path(lhs);
        let v = self.check_assigned_value(a, target, arr, &built, dest);
        if let Some((values, _)) = self.flex_locals.get_mut(&target) {
            if Self::unconstrained_int(&v) {
                values.push((rhs, v.clone()));
            } else {
                self.flex_locals.remove(&target);
            }
        }
        self.holder_flow.store_path = saved_store_path;
        self.note_kill(lhs, &lv.prov.roots, Some(target), &v, killat);

        // A store that may exceed a capacity ends a catch region before
        // the local is assigned (§9.3, effects §3.3).
        if self.catch.frames > 0
            && matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. })
            && self.store_checks(target)
        {
            self.note_fail(super::calls_spec_env::FailKind::Check);
        }
        if let Some(vd) = lv.var {
            self.no_let_reassign(a, vd, "assign to", "assigned");
            if matches!(self.ast.types[target].kind, TypeKind::Slice { .. }) {
                if !self.ast.vardefs[vd].ref_root_known
                    || self.ast.vardefs[vd].ref_prov.roots.unknown()
                {
                    self.bind_ref_provenance(vd, &v);
                } else {
                    self.check_ref_rebind_root(a, vd, &v, "");
                }
            }
            self.ast.vardefs[vd].assigned = true;
            self.ast.vardefs[vd].maybe_assigned = true;
            self.kill_narrow(vd);
        }
    }

    pub fn in_generic_body(&self) -> bool {
        let mut sf = self.frames.last().and_then(|f| f.sf);
        while let Some(fn_id) = sf {
            if self.ast.functions[fn_id].is_generic() {
                return true;
            }
            sf = self.ast.functions[fn_id].outer;
        }
        false
    }

    pub fn check_rebind(&mut self, a: NodeId, lv: &mut LVal) {
        let (lhs, mut rhs) = match &self.ast.nodes[a].kind {
            NodeKind::Assign { lhs, rhs, .. } => (*lhs, *rhs),
            _ => unreachable!(),
        };
        let target = if let Some(vd) = lv.var {
            self.ast.vardefs[vd].ty.unwrap()
        } else {
            lv.ty.unwrap()
        };
        if !matches!(self.ast.types[target].kind, TypeKind::Ref { .. }) {
            let ts = self.type_str(target);
            self.error(
                a,
                format!(".= rebinds references; the target has type {ts}"),
            );
        }
        if let TypeKind::Ref { len_storage, .. } = self.ast.types[target].kind
            && len_storage == Some(IntStorage::Varint)
        {
            self.error(
                a,
                "varint-width relative references are written only at construction",
            );
        }
        if let Some(vd) = lv.var {
            if !self.ast.vardefs[vd].is_var && self.ast.vardefs[vd].assigned {
                let name = &self.ast.vardefs[vd].name;
                self.error(a, format!("cannot rebind let {name}"));
            }
        } else {
            self.no_let_assign(a, lv);
            if !lv.prov.writable {
                self.error(
                    a,
                    "cannot assign through this path (const, or a read-only instantiation, §9.5)",
                );
            }
        }

        let mut v;
        let wasplain;
        let killat = self.storeevents.len();
        {
            let ds = if let Some(vd) = lv.var {
                Dest::from_var(vd, true)
            } else {
                Dest::from_roots(lv.prov.roots.clone(), false, lv.prov.reached)
            };
            let saved_curdst = std::mem::replace(&mut self.curdst, ds);
            let saved_constslot = self.constslot;
            self.constslot = true;
            v = self.check_v(rhs, Some(target));
            if self.binds_ref(&v, Some(target)) {
                let cq = self.ast.types[target].cq;
                rhs = self.auto_ref(rhs, &mut v, !cq);
                if let NodeKind::Assign { rhs: a_rhs, .. } = &mut self.ast.nodes[a].kind {
                    *a_rhs = rhs;
                }
            }
            wasplain = v.ty.is_some_and(|vt| self.is_plain_ref(vt));
            self.check_pool_transfer(v.ty, target, lhs);
            let saved_store_path = self.set_store_path(lhs);
            self.must_fit(&mut v, rhs, target);
            self.holder_flow.store_path = saved_store_path;
            self.check_pool_store(v.ty, lhs);
            self.curdst = saved_curdst;
            self.constslot = saved_constslot;
        }
        self.ast.nodes[rhs].expr_type = v.ty;
        if !v.isnull {
            self.check_reference_rebind_right(lhs, rhs);
        }

        if let Some(vd) = lv.var {
            self.no_let_reassign(a, vd, "rebind", "bound");
            if !self.ast.vardefs[vd].ref_root_known || self.ast.vardefs[vd].ref_prov.roots.unknown()
            {
                self.bind_ref_provenance(vd, &v);
            } else if !v.isnull {
                self.check_ref_rebind_root(a, vd, &v, "");
            }
            self.ast.vardefs[vd].assigned = true;
            self.ast.vardefs[vd].maybe_assigned = true;

            let is_optional = match self.ast.types[target].kind {
                TypeKind::Ref { optional, .. } => optional,
                _ => unreachable!(),
            };
            if is_optional {
                let spec = self.cur_real_frame().spec;
                if let Some(sp) = spec
                    && self.ast.vardefs[vd].owner_spec != Some(sp)
                    && !self.ast.fnspecs[sp].record.rebound_optionals.contains(&vd)
                {
                    self.ast.fnspecs[sp].record.rebound_optionals.push(vd);
                }
                if !v.isnull && wasplain {
                    let narrowed_ty = self.narrowed_ref(target, self.ast.nodes[a].line);
                    self.set_narrowed(vd, Some(narrowed_ty));
                } else {
                    self.ast.vardefs[vd].narrowed = None;
                }
            }
        } else {
            self.note_kill(lhs, &lv.prov.roots, Some(target), &v, killat);
        }
    }

    pub fn pointee_writable(&mut self, lv: &mut LVal, at: NodeId) -> bool {
        if let Some(vd) = lv.var {
            self.require_assigned(vd, at);
            // A const reference's slot is read-only whatever it holds.
            let cq = self.ast.vardefs[vd]
                .ty
                .is_some_and(|t| self.ast.types[t].cq);
            return self.ast.vardefs[vd].ref_prov.writable && !cq;
        }
        let ty = lv.ty.unwrap();
        !self.ast.types[ty].cq
    }

    pub fn pointee_assign(&mut self, a: NodeId, lv: &mut LVal, at: &LVal) {
        let pt = match self.ast.types[lv.ty.unwrap()].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => unreachable!(),
        };
        if !self.pointee_writable(lv, a) {
            let roots = lv.var.map(|vd| self.ast.vardefs[vd].ref_prov.roots.clone());
            let named_const = roots.is_some_and(|roots| {
                roots.any(|r| {
                    r.root.is_some_and(|r| {
                        let d = &self.ast.vardefs[r];
                        if d.is_global && !d.is_var {
                            return true;
                        }
                        // A parameter's class root names the caller's root:
                        // the constant passed whole.
                        d.class_from.is_some_and(|g| {
                            let gd = &self.ast.vardefs[g];
                            gd.is_global
                                && !gd.is_var
                                && gd.ty.is_some_and(|gt| {
                                    let (gt, pt) = (self.load_type(gt), self.load_type(pt));
                                    self.type_eq(gt, pt)
                                })
                        })
                    })
                })
            });
            // (Or a path through a reference whose own type is const.)
            let const_path = lv.var.is_none() && lv.ty.is_some_and(|t| self.ast.types[t].cq);
            if named_const || const_path {
                self.error(
                    a,
                    "cannot assign through this path (const, or a read-only instantiation, §9.5)",
                );
            }
            self.error(
                a,
                "cannot assign through this path; cannot write through this reference: non-writable provenance (§9.5)",
            );
        }
        if let TypeKind::PrimInt(is) = self.ast.types[pt].kind
            && is == IntStorage::Varint
        {
            self.error(a, "varint fields are written only at construction (§3.6)");
        }
        self.assignable_class_check(pt, a);
        let arr = self.resizable_array_in(pt);
        let mut built = Roots::default();
        if arr.is_some() {
            built = at.prov.roots.clone();
        }
        if arr.is_some_and(|at_ty| self.ast.types[at_ty].is_array_kind(ArrayKind::Grow)) {
            self.grow_only_assign_known(a, &built, arr == Some(pt));
        }
        let mut dest = Dest::from_roots(at.prov.roots.clone(), false, at.prov.reached);
        dest.slot = matches!(self.ast.types[pt].kind, TypeKind::Slice { .. });
        let killat = self.storeevents.len();
        let v = self.check_assigned_value(a, pt, arr, &built, dest);
        let lhs = match &self.ast.nodes[a].kind {
            NodeKind::Assign { lhs, .. } => *lhs,
            _ => unreachable!(),
        };
        if matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. }) {
            self.note_kill(lhs, &at.prov.roots, Some(pt), &v, killat);
        }
    }

    pub fn store_into_slot(
        &mut self,
        at: NodeId,
        r: Option<VarDefId>,
        bound: bool,
        slice: Option<TypeId>,
        v: &Val,
        via: &str,
    ) -> bool {
        if bound {
            return false;
        }
        if let Some(sv) = self.slice_var_of(r) {
            return self.rebind_slice_var(at, sv, v, via);
        }
        if !self.is_class_root(r) {
            return false;
        }
        let mut nv = v.clone();
        nv.prov.roots.alts.retain(|a| a.exact || a.from != r);
        if nv.none() {
            return false;
        }
        let mut changed = false;
        let r_depth = self.depth(r);
        let mut candidates = Vec::new();
        self.visible_vars(|tc, x| {
            if let Some(sv) = tc.slice_var_of(Some(x))
                && tc.ast.vardefs[sv].slot_ref
                && !tc.ast.vardefs[sv].is_global
                && tc.depth(Some(sv)) <= r_depth
                && slice
                    .is_some_and(|sl| tc.ast.vardefs[sv].ty.is_some_and(|sty| tc.type_eq(sty, sl)))
            {
                candidates.push(sv);
            }
        });
        for sv in candidates {
            changed = self.rebind_slice_var(at, sv, &nv, " through a reference that may name it")
                || changed;
        }
        changed
    }

    pub fn rebind_slice_var(&mut self, at: NodeId, sv: VarDefId, v: &Val, via: &str) -> bool {
        if !self.ast.vardefs[sv].ref_root_known || self.ast.vardefs[sv].ref_prov.roots.unknown() {
            return false;
        }
        self.note_env_read(sv);
        self.check_ref_rebind_root(at, sv, v, via)
    }

    pub fn check_ref_rebind_root(&mut self, at: NodeId, vd: VarDefId, rv: &Val, via: &str) -> bool {
        let mut changed = false;
        if rv.prov.byte_view && !self.ast.vardefs[vd].ref_prov.byte_view {
            self.ast.vardefs[vd].ref_prov.byte_view = true;
            self.note_fact(vd, 0);
            changed = true;
        }
        if rv.prov.fresh_view && !self.ast.vardefs[vd].ref_prov.fresh_view {
            self.ast.vardefs[vd].ref_prov.fresh_view = true;
            self.note_fact(vd, 0);
            changed = true;
        }

        let rootname = |tc: &Self, r: Option<VarDefId>| -> String {
            r.map_or("static data".to_string(), |id| {
                tc.ast.vardefs[id].name.clone()
            })
        };

        let added = rv
            .prov
            .roots
            .any(|a| !self.ast.vardefs[vd].ref_prov.roots.has(a.root));
        let nr = rv.prov.roots.root(&self.ast.vardefs);
        let old_r = self.ast.vardefs[vd].ref_prov.roots.root(&self.ast.vardefs);

        if added && self.depth(nr) != self.depth(old_r) {
            let vd_name = self.ast.vardefs[vd].name.clone();
            if !via.is_empty() {
                let nr_str = rootname(self, nr);
                let old_str = rootname(self, old_r);
                // Stored by a format overload the literal runs: the store is
                // the literal's rendering call (§3.7).
                if let Some((lit, func, param)) = self.rendering_store(at, vd) {
                    self.error_line(lit, format!(
                        "storing a slice rooted at {nr_str} into {vd_name} through {func}'s parameter {param}: {vd_name} is bound to one rooted at {old_str}, at a different scope depth (§9.2)"
                    ));
                }
                self.error(at, format!(
                    "storing a slice rooted at {nr_str} into {vd_name}{via}: {vd_name} is bound to one rooted at {old_str}, at a different scope depth (§9.2)"
                ));
            }
            let describe = |tc: &Self, r: Option<VarDefId>| -> String {
                let Some(id) = r else {
                    return "static data".to_string();
                };
                if tc.is_temp(Some(id)) {
                    return "a temporary".to_string();
                }
                if !tc.is_class_root(Some(id)) {
                    return tc.ast.vardefs[id].name.clone();
                }
                let from = tc.ultimate_root(Some(id));
                let from_str = if let Some(fid) = from {
                    if tc.ast.vardefs[fid].ty.is_some() && !tc.ast.vardefs[fid].is_global {
                        format!(" ({})", tc.ast.vardefs[fid].name)
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                format!(
                    "the caller's storage behind {}{from_str}",
                    tc.ast.vardefs[id].name
                )
            };
            let old_desc = describe(self, old_r);
            let nr_desc = describe(self, nr);
            // A slice variable declared with its type is re-pointed by a
            // plain assignment, whatever depth its first binding had.
            let declared_slice = matches!(
                self.ast.vardefs[vd].ty.map(|t| &self.ast.types[t].kind),
                Some(TypeKind::Slice { .. })
            ) && matches!(
                &self.ast.nodes[at].kind,
                NodeKind::Assign {
                    op: TType::Assign,
                    ..
                }
            ) && self.declared_with_type(vd);
            // From static data or a global to what still outlives the
            // function: the caller's storage behind a parameter, a global,
            // or a variable of a function this one is nested in.
            let spec = self.cur_real_frame().spec;
            let outlives = |tc: &Self, r: Option<VarDefId>| {
                r.is_none_or(|r| {
                    let d = &tc.ast.vardefs[r];
                    tc.is_class_root(Some(r))
                        || d.is_global
                        || (!d.is_temp
                            && d.ty.is_some()
                            && d.owner_spec.is_some()
                            && d.owner_spec != spec)
                })
            };
            let both_outside = matches!(
                &self.ast.nodes[at].kind,
                NodeKind::Assign {
                    op: TType::Assign | TType::DotAssign,
                    ..
                }
            ) && old_r.is_none_or(|r| self.ast.vardefs[r].is_global)
                && outlives(self, nr);
            if !declared_slice && !both_outside {
                self.error(at, format!(
                    "re-binding {vd_name} with a reference rooted at a different scope depth is not supported; declare a new variable (§9.2): {vd_name} is bound to one rooted at {old_desc}, and this one is rooted at {nr_desc}"
                ));
            }
        }

        // A rebind into a grow-shrink array is no error by itself; the
        // stores and shrinks it makes unsafe are (§5.2).
        if self.ast.vardefs[vd].gs_rebind_at.is_none() {
            let vd_ty = self.ast.vardefs[vd].ty.unwrap();
            let vd_ref_prov = self.ast.vardefs[vd].ref_prov.clone();
            if self.grow_shrink_taint(&vd_ref_prov, vd_ty, None).is_none()
                && self.grow_shrink_taint(&rv.prov, vd_ty, None).is_some()
            {
                // (at the variable assigned)
                let n = match self.ast.nodes[at].kind {
                    NodeKind::Assign { lhs, .. } => lhs,
                    _ => at,
                };
                self.ast.vardefs[vd].gs_rebind_at = Some(self.ast.nodes[n].line);
            }
        }
        self.add_binding(vd, &rv.prov.roots) || changed
    }

    pub fn no_let_assign(&mut self, at: NodeId, lv: &LVal) {
        if lv.letbound && lv.copyof.is_none() {
            if let Some(v) = lv.var {
                self.no_let_reassign(at, v, "assign to", "assigned");
            }
            self.error(at, format!("cannot assign to let {} (§4.4)", lv.letname));
        }
    }

    pub fn no_let_reassign(&mut self, at: NodeId, vd: VarDefId, verb: &str, done: &str) {
        if !self.ast.vardefs[vd].is_var && self.ast.vardefs[vd].maybe_assigned {
            let name = &self.ast.vardefs[vd].name;
            self.error(
                at,
                format!("cannot {verb} let {name}, which may be {done} already (§4.4)"),
            );
        }
    }

    pub fn no_copy_write(&mut self, at: NodeId, lv: &LVal) {
        if let Some(cp) = lv.copyof {
            let name = &self.ast.vardefs[cp].name;
            self.error(at, format!(
                "cannot write {name}: a by-value binding is a copy of the element; bind it by reference (&{name}) to write the element (§6.5)"
            ));
        }
    }

    pub fn whole_writable(&self, lv: &LVal) -> bool {
        lv.var.is_some() || lv.prov.writable
    }

    /// Whether variable `vd` was declared with a written type.
    fn declared_with_type(&self, vd: VarDefId) -> bool {
        let d = &self.ast.vardefs[vd];
        self.ast.nodes.iter().any(|n| {
            matches!(&n.kind, NodeKind::VarDecl { names, ty: Some(_), .. } if names.contains(&d.name))
                && n.line.file_idx == d.line.file_idx
                && n.line.line == d.line.line
        })
    }
}
