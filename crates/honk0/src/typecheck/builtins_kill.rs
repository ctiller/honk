use super::state::*;
use crate::ast::*;
use crate::diag::Line;

pub struct GrowShrinkTarget<'a> {
    pub what: &'a str,
    pub bound: Option<TypeId>,
    pub arr: Option<TypeId>,
    pub viaclass: bool,
}

impl<'a> TypeCheck<'a> {
    pub fn check_grow_shrink(&mut self, at: NodeId, op: &str, recv: NodeId, rv: &Val) {
        let vd = self.ast.nodes[recv].vdef;
        let rv_ty = rv.ty.unwrap();
        let at_type = if self.ast.types[rv_ty].is_plain_ref() {
            self.ast.types[rv_ty].ref_sub().unwrap()
        } else {
            rv_ty
        };
        let roots = if let Some(v) = vd {
            let viaref = self.ast.vardefs[v]
                .ty
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
            if viaref {
                self.ref_roots_of(v)
            } else {
                Self::roots_of(Some(v))
            }
        } else {
            rv.prov.roots.clone()
        };
        if !self.shrink_roots_known(&roots) {
            self.error(
                at,
                format!("{op} through a reference whose array is not known (§5.1)"),
            );
        }
        let expr = self.receiver_str(recv, rv);
        self.shrink_through(at, op, &expr, &roots, at_type, ShrinkBalance::Unbalanced);
    }

    pub fn grow_only_assign_known(&mut self, a: NodeId, built: &Roots, whole: bool) {
        if !self.shrink_roots_known(built) {
            let what = if whole {
                "a grow-only array"
            } else {
                "a value holding a grow-only array"
            };
            self.error(
                a,
                format!("cannot assign {what} through a reference whose array is not known (§5.1)"),
            );
        }
    }

    pub fn shrink_may_free(
        &mut self,
        root: VarDefId,
        bound: Option<TypeId>,
        growonly: bool,
        of: Option<TypeId>,
        byteview: bool,
    ) -> bool {
        if byteview {
            return match bound {
                Some(b) => self.viewable(b),
                None => self.may_be_viewed(root),
            };
        }
        if let Some(b) = bound {
            return of.is_none_or(|of_t| {
                if growonly {
                    self.can_contain(b, of_t)
                } else {
                    self.grow_shrink_contains(b, of_t)
                }
            });
        }
        if growonly {
            let st = self.shrunk_type(root, None);
            return of.is_none_or(|of_t| st.is_none_or(|s| self.can_contain(s, of_t)));
        }
        self.grow_shrink_can_hold(root, of)
    }

    pub fn shrink_may_move(
        &mut self,
        root: VarDefId,
        bound: Option<TypeId>,
        t: Option<TypeId>,
    ) -> bool {
        let Some(t) = t else {
            return true;
        };
        if let Some(b) = bound {
            return self.can_contain(b, t) || self.can_contain(t, b);
        }
        let Some(rt) = self.ast.vardefs[root].ty else {
            return true;
        };
        let lt = self.load_type(rt);
        self.can_contain(lt, t)
    }

    pub fn check_held_shrinks(
        &mut self,
        at: NodeId,
        op: &str,
        root: VarDefId,
        what: &str,
        growonly: bool,
        bound: Option<TypeId>,
    ) {
        self.held_operands(|tc, h| {
            let node = h.node;
            let v = &h.v;
            let location = h.location;
            let render = h.render;
            let elems = h.elems;
            let loop_node = h.loop_node;
            let reread = h.reread;
            let inplace = h.inplace;

            if let Some(ln) = loop_node
                && let Some(lv) = tc.ast.nodes[ln].vdef
                    && !tc.ast.vardefs[root].is_global && !tc.is_class_root(Some(root)) && tc.depth(Some(root)) >= tc.depth(Some(lv)) {
                        return;
                    }
            let v_ty = v.ty.unwrap();
            let path = !inplace && matches!(tc.ast.types[v_ty].kind, TypeKind::Ref { .. })
                && tc.class_of(tc.ast.types[v_ty].ref_sub().unwrap()) == SizeClass::Resizable;
            let mayfree = if inplace {
                tc.shrink_may_move(root, bound, Some(tc.ast.types[v_ty].ref_sub().unwrap_or(v_ty)))
            } else {
                let pt = tc.pointee_of(v_ty);
                tc.shrink_may_free(root, bound, growonly, Some(pt), v.byte_view)
            };
            let mut held = !path && mayfree && v.prov.roots.any(|a| {
                if !growonly && !inplace && a.slotread { return false; }
                if (growonly || inplace) && a.classread {
                    return a.root.is_some_and(|r| tc.class_read_may_point_into(r, root, bound, inplace));
                }
                a.root == Some(root) || (!a.exact && tc.depth(a.root) >= tc.depth(Some(root)))
            });
            let reaches = if matches!(tc.ast.types[v_ty].kind, TypeKind::Ref { .. }) {
                let sub = tc.ast.types[v_ty].ref_sub().unwrap();
                if growonly { tc.holds_plain_ref(sub) } else { matches!(tc.ast.types[sub].kind, TypeKind::Slice { .. }) }
            } else {
                growonly && matches!(tc.ast.types[v_ty].kind, TypeKind::Slice { .. }) && tc.holds_plain_ref(tc.ast.types[v_ty].slice_sub().unwrap())
            };
            let mut elemsrefer = false;
            if !held && !location && !reread && reaches {
                held = tc.held_refs_may_point_into(None, v, v_ty, root, bound, growonly);
                elemsrefer = held && matches!(tc.ast.types[v_ty].kind, TypeKind::Slice { .. });
            }
            if !held { return; }
            let sec = if growonly { " (§5.1)" } else { " (§5.2)" };
            let shrink = format!("cannot {op}{}: ", if growonly { format!(" {what}") } else { String::new() });
            let mut expr = tc.expr_str(node);
            if let Some(render_str) = render {
                if expr.contains('\n') { expr = "its argument".to_string(); }
                tc.error_call(at, format!("{shrink}{render_str} runs it in the middle of rendering {expr}, which may refer into {what}{sec}"));
            }
            if let Some(ln) = loop_node {
                if expr.contains('\n') {
                    expr = if reread { "a reference or slice on the path to its sequence".to_string() } else { "its sequence".to_string() };
                }
                let where_str = tc.where_line(tc.ast.nodes[ln].line);
                let middle = if reread { format!(" reads {expr} again on every iteration, which may lie in ") }
                else if elemsrefer { format!(" iterates {expr}, whose elements may refer into ") }
                else if tc.ast.types[tc.ast.nodes[node].expr_type.unwrap_or(v_ty)].is_ref_or_slice() { format!(" iterates {expr}, which may refer into ") }
                else { format!(" iterates {expr} in place, which may lie in ") };
                tc.error(at, format!("{shrink}the for loop at {where_str}{middle}{what}{sec}"));
            }
            if expr.contains('\n') { expr = "the value".to_string(); }
            let node_line = tc.ast.nodes[node].line;
            let at_line = tc.ast.nodes[at].line;
            if node_line.line != at_line.line || node_line.file_idx != at_line.file_idx {
                expr = format!("{expr} (at {})", tc.where_line(node_line));
            }
            if location { tc.error(at, format!("{shrink}{expr}, which the assignment writes after it, may be in {what}{sec}")); }
            if elems {
                let m = if elemsrefer { "may refer into " } else { "may be in " };
                tc.error(at, format!("{shrink}the elements of {expr}, which the statement reads after it, {m}{what}{sec}"));
            }
            tc.error(at, format!("{shrink}{expr}, evaluated earlier in the statement, may still refer into {what}{sec}"));
        });
    }

    pub fn kill_path(&self, n: NodeId, base: &mut Option<VarDefId>, path: &mut String) -> bool {
        match &self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => {
                let Some(vd) = self.ast.nodes[n].vdef else {
                    return false;
                };
                if self.ast.vardefs[vd].is_global || self.ast.vardefs[vd].is_temp {
                    return false;
                }
                if let Some(vt) = self.ast.vardefs[vd].ty
                    && self.ast.types[vt].is_ref_or_slice()
                    && (!matches!(self.ast.types[vt].kind, TypeKind::Ref { .. })
                        || self.ast.vardefs[vd].is_var)
                {
                    return false;
                }
                *base = Some(vd);
                path.clear();
                true
            }
            NodeKind::Dot { obj, name, .. } => {
                if self.ast.nodes[n].field_idx < 0 {
                    return false;
                }
                let Some(ot) = self.ast.nodes[*obj].expr_type else {
                    return false;
                };
                if matches!(self.ast.types[ot].kind, TypeKind::Ref { .. }) {
                    if !matches!(self.ast.nodes[*obj].kind, NodeKind::Ident { .. })
                        || !self.kill_path(*obj, base, path)
                    {
                        return false;
                    }
                } else if !matches!(self.ast.types[ot].kind, TypeKind::Struct { .. })
                    || !self.kill_path(*obj, base, path)
                {
                    return false;
                }
                path.push('.');
                path.push_str(name);
                true
            }
            // An element of a fixed-size array value at a constant index.
            NodeKind::Index { obj, idx } => {
                let NodeKind::IntLit { val, .. } = self.ast.nodes[*idx].kind else {
                    return false;
                };
                let Some(ot) = self.ast.nodes[*obj].expr_type else {
                    return false;
                };
                if !matches!(
                    self.ast.types[ot].kind,
                    TypeKind::Array {
                        akind: ArrayKind::Fixed,
                        size,
                        ..
                    } if val >= 0 && val < size
                ) || !self.kill_path(*obj, base, path)
                {
                    return false;
                }
                path.push_str(&format!("[{val}]"));
                true
            }
            _ => false,
        }
    }

    /// The kill path assignment `lhs` stores into, while its value is
    /// checked (§5.1 emptied holders).
    pub fn set_store_path(&mut self, lhs: NodeId) -> Option<(VarDefId, String)> {
        let mut base = None;
        let mut path = String::new();
        let now = if self.kill_path(lhs, &mut base, &mut path) {
            base.map(|b| (b, path))
        } else {
            None
        };
        std::mem::replace(&mut self.holder_flow.store_path, now)
    }

    pub fn note_kill(
        &mut self,
        lval: NodeId,
        loc: &Roots,
        target: Option<TypeId>,
        v: &Val,
        at: usize,
    ) {
        let Some(target) = target else {
            return;
        };
        if !self.holds_plain_ref(target) {
            return;
        }
        let held = self.contents_of(v);
        if !held.only_static() || held.unknown || !loc.exact() {
            return;
        }
        let Some(container) = loc.root(&self.ast.vardefs) else {
            return;
        };
        if self.ast.vardefs[container].is_global || self.is_temp(Some(container)) {
            return;
        }
        let mut base = None;
        let mut path = String::new();
        if !self.kill_path(lval, &mut base, &mut path) {
            return;
        }
        let b = base.unwrap();
        if let Some(bt) = self.ast.vardefs[b].ty
            && !self.ast.types[bt].is_ref_or_slice()
            && b != container
        {
            return;
        }
        self.cur
            .kills
            .retain(|k| !(k.container == Some(container) && k.base == Some(b) && k.path == path));
        // An emptying of the holder whose only stores since were under this
        // path holds again from here: those stores are overwritten (§5.1).
        for k in &mut self.cur.kills {
            if k.container == Some(container)
                && k.base == Some(b)
                && path_within(&path, &k.path)
                && k.dirty.as_ref().is_some_and(|d| path_within(d, &path))
            {
                k.at = at;
                k.dirty = None;
            }
        }
        self.cur.kills.push(Kill {
            container: Some(container),
            base: Some(b),
            path,
            at,
            dirty: None,
        });
    }

    pub fn killed_for(
        &mut self,
        c: VarDefId,
        base: Option<VarDefId>,
        t: TypeId,
        arr: Option<TypeId>,
        since: &mut usize,
    ) -> bool {
        *since = usize::MAX;
        if self.cur.kills.is_empty() {
            return false;
        }
        let eff_base = if let Some(b_id) = base {
            if b_id == c {
                Some(c)
            } else if let Some(bt) = self.ast.vardefs[b_id].ty
                && let Some(ct) = self.ast.vardefs[c].ty
                && !self.ast.types[ct].is_ref_or_slice()
                && let TypeKind::Ref { sub, .. } = self.ast.types[bt].kind
            {
                let sub_t = self.load_type(sub);
                let ct_t = self.load_type(ct);
                if self.type_eq(sub_t, ct_t) {
                    Some(c)
                } else {
                    Some(b_id)
                }
            } else {
                Some(b_id)
            }
        } else {
            None
        };
        fn emptied(
            tc: &mut TypeCheck,
            c: VarDefId,
            base: Option<VarDefId>,
            arr: Option<TypeId>,
            since: &mut usize,
            ft: TypeId,
            path: &str,
        ) -> bool {
            let kills = tc.cur.kills.clone();
            for k in &kills {
                if k.container != Some(c) {
                    continue;
                }
                let kb = if let Some(b) = k.base {
                    if b == c {
                        Some(c)
                    } else if let Some(bt) = tc.ast.vardefs[b].ty
                        && let TypeKind::Ref { sub, .. } = tc.ast.types[bt].kind
                        && let Some(ct) = tc.ast.vardefs[c].ty
                        && !tc.ast.types[ct].is_ref_or_slice()
                    {
                        let lsub = tc.load_type(sub);
                        let lct = tc.load_type(ct);
                        if tc.type_eq(lsub, lct) {
                            Some(c)
                        } else {
                            Some(b)
                        }
                    } else {
                        Some(b)
                    }
                } else {
                    None
                };
                if !(kb == Some(c) && k.path.is_empty()) && (kb != base || k.path != path) {
                    continue;
                }
                *since = (*since).min(k.at);
                return true;
            }
            if !tc.can_hold_view_into(ft, arr) {
                return true;
            }
            // A fixed-size array, element by element.
            if let TypeKind::Array {
                akind: ArrayKind::Fixed,
                sub,
                size,
                ..
            } = tc.ast.types[ft].kind
            {
                if size < 0 {
                    return false;
                }
                let et = tc.load_type(sub);
                return (0..size).all(|i| {
                    let subpath = format!("{path}[{i}]");
                    emptied(tc, c, base, arr, since, et, &subpath)
                });
            }
            if !matches!(tc.ast.types[ft].kind, TypeKind::Struct { .. }) {
                return false;
            }
            let si = tc.get_struct_inst(ft);
            let ftypes = tc.ast.structinsts[si].ftypes.clone();
            let fields = tc.ast.structs[tc.ast.structinsts[si].st].fields.clone();
            for (i, f) in fields.iter().enumerate() {
                if f.is_pad || i >= ftypes.len() || ftypes[i].is_none() {
                    continue;
                }
                let subpath = format!("{path}.{}", f.name);
                if !emptied(tc, c, base, arr, since, ftypes[i].unwrap(), &subpath) {
                    return false;
                }
            }
            true
        }
        emptied(self, c, eff_base, arr, since, t, "") && *since != usize::MAX
    }

    pub fn kill_part_type(&mut self, k: &Kill) -> Option<TypeId> {
        let b = k.base?;
        let mut t = self.ast.vardefs[b].ty?;
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
            t = sub;
        }
        t = self.load_type(t);
        let mut at = 0;
        while at < k.path.len() {
            let end = k.path[at + 1..]
                .find('.')
                .map_or(k.path.len(), |pos| at + 1 + pos);
            let name = &k.path[at + 1..end];
            at = end;
            if !matches!(self.ast.types[t].kind, TypeKind::Struct { .. }) {
                return None;
            }
            let si = self.get_struct_inst(t);
            let mut ft = None;
            for (i, f) in self.ast.structs[self.ast.structinsts[si].st]
                .fields
                .iter()
                .enumerate()
            {
                if !f.is_pad && f.name == name && i < self.ast.structinsts[si].ftypes.len() {
                    ft = self.ast.structinsts[si].ftypes[i];
                }
            }
            t = self.load_type(ft?);
        }
        Some(t)
    }

    pub fn call_may_write(&mut self, spec: FnSpecId, argvals: &[Val], k: &Kill) -> bool {
        let part = self.kill_part_type(k);
        let Some(part_t) = part else {
            return true;
        };
        if self.ast.fnspecs[spec].is_fun_val {
            return true;
        }
        // A nested function's call voids an emptying only when it captures
        // something: the holder or the array among it (§5.1).
        if self.ast.functions[self.ast.fnspecs[spec].sf].is_nested {
            let mut named = Vec::new();
            if self.named_outside(spec, &mut named) || !named.is_empty() {
                return true;
            }
        }
        for (_, fb) in &self.ast.fnspecs[spec].fn_vals {
            if fb.fv.is_some() {
                return true;
            }
            for &sf in &fb.set {
                if self.ast.functions[sf].is_nested {
                    return true;
                }
            }
            if let Some(named) = fb.named
                && self.ast.functions[named].is_nested
            {
                return true;
            }
        }
        let overlaps = |tc: &mut Self, t: Option<TypeId>| -> bool {
            let Some(t_id) = t else {
                return false;
            };
            tc.may_hold_value_of(t_id, part_t) || tc.may_hold_value_of(part_t, t_id)
        };
        let arg_types = self.ast.fnspecs[spec].arg_types.clone();
        for (i, &pt) in arg_types.iter().enumerate() {
            if matches!(self.ast.types[pt].kind, TypeKind::Fn { .. }) {
                return true;
            }
            let mut reach = pt;
            if self.ast.types[pt].is_ref_or_slice() {
                reach = self.pointee_of(pt);
                let mayname = i >= argvals.len()
                    || argvals[i].unknown()
                    || argvals[i].prov.roots.any(|a| {
                        a.root.is_none()
                            || self.may_alias_roots(a.root, a.exact, k.container, true) != Alias::No
                    });
                if mayname && overlaps(self, Some(reach)) {
                    return true;
                }
            }
            let mut reached = Vec::new();
            self.reached_through_refs(reach, &mut reached);
            for t in reached {
                if overlaps(self, Some(t)) {
                    return true;
                }
            }
        }
        false
    }

    pub fn grow_only_shrink_at(
        &mut self,
        c: NodeId,
        op: &str,
        vd: VarDefId,
        target: GrowShrinkTarget<'_>,
    ) {
        let what = target.what;
        let bound = target.bound;
        let arr = target.arr;
        let viaclass = target.viaclass;
        let saved_shrunkclass = self.shrunkclass;
        let saved_shrunkclasstype = self.shrunkclasstype;
        if bound.is_none() && self.ast.vardefs[vd].ty.is_none() && arr.is_some() {
            self.shrunkclass = Some(vd);
            self.shrunkclasstype = arr;
        }
        if self.frames.last().unwrap().spec.is_none() {
            self.error(
                c,
                format!("cannot {op} {what} in a global initializer (§5.1)"),
            );
        }
        let arrtype = self.shrunk_type(vd, bound);
        self.check_held_shrinks(c, op, vd, what, true, bound);
        self.stored_behind_slot_params(c, (op, what), vd, arrtype);
        self.shrink_scan_vars(|tc, v| {
            if tc.ast.vardefs[v].ty.is_none() || (v == vd && (bound.is_some() || !arrtype.is_some_and(|at| tc.refs_beside_tail(at)))) {
                return;
            }
            let saved_paths_live = tc.pathslive;
            if tc.rebuilding && tc.exposed_later(v) { tc.pathslive = true; }
            let t = tc.ast.vardefs[v].ty.unwrap();
            if tc.ast.types[t].is_ref_or_slice() && tc.ast.vardefs[v].component_owner.is_none() {
                let path = matches!(tc.ast.types[t].kind, TypeKind::Ref { .. })
                    && tc.class_of(tc.ast.types[t].ref_sub().unwrap()) == SizeClass::Resizable;
                let pt = tc.pointee_of(t);
                let byte_view = tc.ast.vardefs[v].ref_prov.byte_view;
                let into = !path && tc.shrink_may_free(vd, bound, true, Some(pt), byte_view)
                    && tc.ref_may_point_into(v, vd, true, bound);
                let held = if matches!(tc.ast.types[t].kind, TypeKind::Ref { .. }) {
                    tc.ast.types[t].ref_sub().unwrap()
                } else {
                    tc.ast.types[t].slice_sub().unwrap()
                };
                let ref_prov = tc.ast.vardefs[v].ref_prov.clone();
                let via = !into && tc.holds_plain_ref(held) && tc.held_refs_may_point_into(Some(v), &ref_prov, t, vd, bound, true);
                if (!into && !via) || !tc.used_after(v) {
                    tc.stored_behind_param(c, (op, what), v, vd, t, arrtype);
                    tc.pathslive = saved_paths_live;
                    return;
                }
                if via {
                    let msg = if matches!(tc.ast.types[t].kind, TypeKind::Slice { .. }) {
                        if matches!(tc.ast.types[held].kind, TypeKind::Slice { .. }) { "the slices it views may point into it" } else { "what it views may hold a reference or slice into it" }
                    } else if matches!(tc.ast.types[held].kind, TypeKind::Slice { .. }) {
                        "the slice it refers to may point into it"
                    } else {
                        "what it refers to may hold a reference or slice into it"
                    };
                    let vname = tc.holder_field_path(v, what);
                    // A store this function made there is named as such.
                    if tc.ast.vardefs[v].is_param
                        && matches!(tc.ast.types[t].kind, TypeKind::Ref { .. })
                        && let Some(cr) = tc.ref_root_of(v)
                    {
                        let mut wl = Line::default();
                        if tc.holder_may_point_into((cr, vd), arrtype, 0, Some(&mut wl), None, None)
                            && wl.line > 0
                        {
                            let where_str = tc.where_line(wl);
                            // Named as the shrink writes its target, beside
                            // the holder's other field (§5.1 rule 4).
                            let written = tc.shrink_written(c, what);
                            let vname = tc.holder_field_path(v, &written);
                            tc.error(c, format!("cannot {op} {written} while {vname} is still used: a reference into it was stored there at {where_str} (§5.1)"));
                        }
                    }
                    if let Some((call, callee)) = tc.member_call_outside(v) {
                        let at = tc.callee_name_at(call);
                        tc.error_line(at, format!("cannot call {callee}: it shrinks {what} while {vname} is still used: {msg} (§9.6)"));
                    }
                    tc.error(c, format!("cannot {op} {what} while {vname} is still used: {msg} (§5.1)"));
                }
            } else {
                // Another parameter holding references is disjoint from the
                // function's `excl` parameter's target; the call judges it (§9.6).
                // Stores this function's own body made into the holder.
                let own_store = tc.cur_real_frame().sf.is_none_or(|sf| {
                    let (lo, hi) = (tc.ast.functions[sf].line, tc.ast.functions[sf].end);
                    let in_span = |e: &StoreEvent| {
                        e.at.file_idx == lo.file_idx
                            && (lo.line, lo.col) <= (e.at.line, e.at.col)
                            && (e.at.line, e.at.col) <= (hi.line, hi.col)
                    };
                    if tc.stores_by_container.get(&v).is_some_and(|idxs| {
                        idxs.iter()
                            .any(|&i| tc.storeevents.get(i).is_some_and(in_span))
                    }) {
                        return true;
                    }
                    tc.storeevents
                        .iter()
                        .any(|e| (e.root == Some(vd) || e.src == Some(vd)) && in_span(e))
                });
                // (So is a variable the function captures.)
                let outside = tc.ast.vardefs[v].is_param
                    || tc.frames.last().is_some_and(|f| {
                        f.sf.is_some() && tc.depth(Some(v)) <= f.scopebase as i32
                    });
                if !tc.holds_plain_ref(t) || (outside && !own_store && tc.excl_param_class(vd)) {
                    tc.pathslive = saved_paths_live;
                    return;
                }
                let mut where_line = Line::default();
                let mut hit = 0;
                let mut via = None;
                let mut from = tc.live_event_base(v);
                let mut since = 0;
                if !tc.pathslive {
                    let loaded = tc.load_type(t);
                    if tc.killed_for(v, Some(v), loaded, arrtype, &mut since) {
                        from = from.max(since);
                    }
                }
                if !tc.holder_may_point_into((v, vd), arrtype, from, Some(&mut where_line), Some(&mut hit), Some(&mut via)) || !tc.used_after(v) {
                    tc.pathslive = saved_paths_live;
                    return;
                }
                let stored = if let Some(vt) = via {
                    if matches!(tc.ast.types[vt].kind, TypeKind::Slice { .. }) {
                        "a reference to a slice that may point into it"
                    } else {
                        "a reference to what may hold a reference or slice into it"
                    }
                } else {
                    "a reference into it"
                };
                let where_str = tc.where_line(where_line);
                if tc.carried_event(hit) {
                    tc.error(c, format!("cannot {op} {what} while {} is in scope: {stored} is stored there at {where_str}, which the next iteration reaches (§5.1)", tc.ast.vardefs[v].name));
                }
                tc.rhs_names_holder(v);
                if let Some((call, _)) = tc.member_call_outside(v) {
                    let (at, written) = (tc.callee_name_at(call), tc.callee_written(call));
                    let vn = tc.ast.vardefs[v].name.clone();
                    tc.error_line(at, format!("cannot call {written}: it shrinks {what} while {vn} is still used: {stored} was stored there at {where_str} (§9.6)"));
                }
                tc.error_call(c, format!("cannot {op} {what} while {} is still used: {stored} was stored there at {where_str} (§5.1)", tc.ast.vardefs[v].name));
            }
            let why = if tc.ast.vardefs[v].ref_prov.roots.exact() { String::new() } else { tc.read_back_why(&tc.ast.vardefs[v].ref_prov.roots) };
            let why_suffix = if why.is_empty() { String::new() } else { format!("; {why}") };
            if let Some((call, callee)) = tc.member_call_outside(v) {
                let vn = tc.ast.vardefs[v].name.clone();
                let at = tc.callee_name_at(call);
                tc.error_line(at, format!("cannot call {callee}: it shrinks {what} while {vn} is still used, and {vn} may refer into {what} (§9.6)"));
            }
            tc.error(c, format!("cannot {op} {what} while {} is still used: it may hold a reference or slice into it{why_suffix} (§5.1)", tc.ast.vardefs[v].name));
        });
        if viaclass {
            self.shrunkclass = saved_shrunkclass;
            self.shrunkclasstype = saved_shrunkclasstype;
            return;
        }
        let prefix = format!("cannot {op} {what}");
        if self.ast.vardefs[vd].is_global {
            self.note_global_shrink(c, &prefix, vd, bound);
        }
        self.note_live_views(c, &prefix, vd, what, true, bound);
        self.note_shrink(vd, bound, ShrinkBalance::Unbalanced);
        self.note_shrink_order(vd, bound);
        self.shrunkclass = saved_shrunkclass;
        self.shrunkclasstype = saved_shrunkclasstype;
    }
}

/// Whether kill path `p` is `outer` or lies under it (`.a[1].r` under `.a`).
fn path_within(p: &str, outer: &str) -> bool {
    p.strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.') || rest.starts_with('['))
}
