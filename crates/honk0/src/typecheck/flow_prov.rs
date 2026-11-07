use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn push_scope(&mut self, kind: ScopeKind, node: Option<NodeId>) {
        self.scopeserial += 1;
        let serial = self.scopeserial;
        let varbase = self.vars.len();
        let fnbase = self.localfns.len();
        self.scopes.push(Scope {
            kind,
            serial,
            varbase,
            fnbase,
            node,
            ..Default::default()
        });
    }

    pub fn pop_scope(&mut self) {
        let s = self.scopes.last().expect("pop_scope on empty stack");
        let (varbase, fnbase) = (s.varbase, s.fnbase);
        for i in varbase..self.vars.len() {
            let v = self.vars[i];
            if self.is_pending_array(self.ast.vardefs[v].ty) {
                let name = &self.ast.vardefs[v].name;
                let line = self.ast.vardefs[v].line;
                self.error_line(line, format!(
                    "the element type of {name} was never determined: nothing was pushed or appended into it, and no array was assigned to it"
                ));
            }
        }
        self.vars.truncate(varbase);
        self.localfns.truncate(fnbase);
        self.scopes.pop();
    }

    pub fn may_be_viewed(&mut self, r: VarDefId) -> bool {
        let Some(t) = self.ast.vardefs[r].ty else {
            return true;
        };
        if is_ref_or_slice(&self.ast.types[t]) {
            return true;
        }
        let loaded = self.load_type(t);
        self.viewable(loaded)
    }

    pub fn viewable(&mut self, t: TypeId) -> bool {
        if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            let mut why = String::new();
            return self.image_safe(sub, &mut why) || self.viewable(sub);
        }
        self.any_field(t, |tc, ft| tc.viewable(ft))
    }

    pub fn ref_may_point_into(
        &mut self,
        v: VarDefId,
        root: VarDefId,
        growonly: bool,
        bound: Option<TypeId>,
    ) -> bool {
        if self.ast.vardefs[v].ref_root_known {
            let alts = self.ast.vardefs[v].ref_prov.roots.alts.clone();
            for a in alts {
                if self.different_components(
                    a.root,
                    a.exact || a.projected,
                    Some(root),
                    bound.is_none(),
                ) {
                    continue;
                }
                if growonly && a.classread && !self.ast.vardefs[v].is_var {
                    if let Some(aroot) = a.root
                        && self.class_read_may_point_into(aroot, root, bound, false)
                    {
                        return true;
                    }
                    continue;
                }
                if a.root == Some(root)
                    || (!a.exact
                        && self.depth(a.root) >= self.depth(Some(root))
                        && !(self.is_class_root(a.root) && self.is_class_root(Some(root))))
                {
                    return true;
                }
            }
        }
        self.ref_may_retarget(v, root)
    }

    pub fn class_read_may_point_into(
        &mut self,
        cls: VarDefId,
        root: VarDefId,
        bound: Option<TypeId>,
        inplace: bool,
    ) -> bool {
        let arrtype = self.shrunk_type(root, bound);
        // Read out of the function's own `excl` storage: it links where the
        // caller's stores into that storage did (§5.1, §9.6).
        if cls == root
            && self.excl_param_class(root)
            && let Some(r) = self.ast.vardefs[cls].class_from
        {
            let mut wl = Line::default();
            if self.holder_may_point_into((r, r), arrtype, 0, Some(&mut wl), None, None) {
                return true;
            }
        }
        let mut where_loc = Line::default();
        let saved = self.pathslive;
        self.pathslive = saved || inplace;
        let event_base = self.live_event_base(cls);
        let res = self.holder_may_point_into(
            (cls, root),
            arrtype,
            event_base,
            Some(&mut where_loc),
            None,
            None,
        );
        self.pathslive = saved;
        res
    }

    pub fn ref_may_retarget(&mut self, v: VarDefId, root: VarDefId) -> bool {
        if !self.ast.vardefs[v].ref_root_known {
            return !self.unbound_is_bottom()
                && self.depth(Some(v)) >= self.depth(Some(root))
                && !self.bindings_avoid(v, root);
        }
        // A record of exact bindings is complete as checking goes: a later
        // rebind is checked where it is made, a loop's on its next pass.
        let roots = &self.ast.vardefs[v].ref_prov.roots;
        if roots.exact() && roots.alts.iter().all(|a| !a.slotread) {
            return false;
        }
        // A slot declared before the array views only what is on its record
        // (§5.1): nothing binds it to the array before the array exists.
        let (vl, rl) = (self.ast.vardefs[v].line, self.ast.vardefs[root].line);
        let before = vl.file_idx == rl.file_idx && (vl.line, vl.col) < (rl.line, rl.col);
        self.ast.vardefs[v].is_var
            && !before
            && self.depth(self.ast.vardefs[v].ref_prov.roots.root(&self.ast.vardefs))
                == self.depth(Some(root))
            && !self.bindings_avoid(v, root)
    }

    pub fn slot_readable(&mut self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
            || matches!(
                self.ast.types[t].kind,
                TypeKind::Ref {
                    len_storage: None,
                    ..
                }
            )
    }

    pub fn held_refs_may_point_into(
        &mut self,
        v: Option<VarDefId>,
        p: &Prov,
        t: TypeId,
        root: VarDefId,
        bound: Option<TypeId>,
        growonly: bool,
    ) -> bool {
        let is_slice = matches!(self.ast.types[t].kind, TypeKind::Slice { .. });
        let sub = match self.ast.types[t].kind {
            TypeKind::Slice { sub } => sub,
            TypeKind::Ref { sub, .. } => sub,
            _ => unreachable!(),
        };

        let slotof = |tc: &Self, r: Option<VarDefId>| -> Option<VarDefId> {
            if is_slice {
                return None;
            }
            let r_id = r?;
            if tc.ast.vardefs[r_id].ty.is_none()
                && matches!(tc.ast.types[sub].kind, TypeKind::Slice { .. })
            {
                return tc.ast.vardefs[r_id].held_slice;
            }
            if let Some(rt) = tc.ast.vardefs[r_id].ty
                && is_ref_or_slice(&tc.ast.types[rt])
            {
                return Some(r_id);
            }
            None
        };

        let byteview = p.byte_view
            || p.roots.any(|a| {
                let slot = slotof(self, a.root);
                a.root
                    .is_some_and(|r| self.ast.vardefs[r].content_byte_view)
                    || slot.is_some_and(|s| self.ast.vardefs[s].ref_prov.byte_view)
            });

        let mut pointees = Vec::new();
        if growonly {
            self.reached_through_refs(sub, &mut pointees);
        } else {
            self.ref_pointees(sub, &mut pointees);
        }

        let mut freed = false;
        for &pt in &pointees {
            freed = freed
                || ((self.pathslive || self.class_of(pt) != SizeClass::Resizable)
                    && self.shrink_may_free(
                        root,
                        bound,
                        growonly,
                        Some(pt),
                        byteview && is_u8(&self.ast.types[pt]),
                    ));
        }
        if !freed {
            return false;
        }

        if let Some(vid) = v
            && !self.ast.vardefs[vid].ref_root_known
        {
            return !self.unbound_is_bottom() && self.depth(Some(vid)) >= self.depth(Some(root));
        }

        for a in &p.roots.alts {
            let r = a.root;
            let slot = slotof(self, r);
            if growonly && a.classread && !v.is_some_and(|vid| self.ast.vardefs[vid].is_var) {
                if let Some(rid) = r
                    && self.class_read_may_point_into(rid, root, bound, false)
                {
                    return true;
                }
                continue;
            }

            let holder = growonly
                && (is_slice || !matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
                && r.is_some_and(|rid| {
                    !self.ast.vardefs[rid].is_global
                        && a.exact
                        && (self.ast.vardefs[rid].ty.is_some() || self.is_class_root(Some(rid)))
                        && slot.is_none()
                        && !v.is_some_and(|vid| self.ast.vardefs[vid].is_var)
                });

            let mut since = 0usize;
            let emptied = if holder && !is_slice && v.is_some() && !self.pathslive {
                let st = self.shrunk_type(root, bound);
                self.killed_for(r.unwrap(), v, sub, st, &mut since)
            } else {
                false
            };

            if r == Some(root) && (!holder || is_slice || bound.is_some()) && !emptied {
                return true;
            }

            if growonly && (is_slice || !matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
            {
                if r.is_none_or(|rid| self.ast.vardefs[rid].is_global) {
                    continue;
                }
                if holder {
                    let arrtype = self.shrunk_type(root, bound);
                    let mut where_loc = Line::default();
                    let rid = r.unwrap();
                    let mut from = self.live_event_base(rid);
                    if emptied {
                        from = from.max(since);
                    }
                    if self.holder_may_point_into(
                        (rid, root),
                        arrtype,
                        from,
                        Some(&mut where_loc),
                        None,
                        None,
                    ) {
                        return true;
                    }
                    continue;
                }
            }

            if r.is_some_and(|rid| self.ast.vardefs[rid].ty.is_none())
                && a.exact
                && let Some(s) = slot
            {
                if self.ref_may_point_into(s, root, false, None)
                    || (v.is_some_and(|vid| self.ast.vardefs[vid].is_var)
                        && self.depth(r) >= self.depth(Some(root)))
                {
                    return true;
                }
                if growonly
                    && let TypeKind::Slice { sub: ssub } = self.ast.types[sub].kind
                    && self.holds_plain_ref(ssub)
                {
                    let slot_ref = self.ast.vardefs[s].ref_prov.clone();
                    let slot_ty = self.ast.vardefs[s].ty.unwrap();
                    if self.held_refs_may_point_into(
                        Some(s),
                        &slot_ref,
                        slot_ty,
                        root,
                        bound,
                        growonly,
                    ) {
                        return true;
                    }
                }
                continue;
            }

            if growonly
                || !a.exact
                || (r.is_some_and(|rid| self.ast.vardefs[rid].ty.is_none())
                    && matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
            {
                if self.depth(r) >= self.depth(Some(root)) {
                    return true;
                }
                continue;
            }

            if let Some(s) = slot {
                if self.ref_may_point_into(s, root, false, None)
                    || (v.is_some_and(|vid| self.ast.vardefs[vid].is_var)
                        && self.depth(Some(s)) >= self.depth(Some(root)))
                {
                    return true;
                }
                continue;
            }

            if r.is_some_and(|rid| self.ast.vardefs[rid].ty.is_none()) && !self.is_temp(r) {
                if v.is_some_and(|vid| self.ast.vardefs[vid].is_var)
                    && self.depth(r) == self.depth(Some(root))
                {
                    return true;
                }
                continue;
            }

            if self.depth(r) == self.depth(Some(root)) {
                return true;
            }
        }
        false
    }

    pub fn slot_view(&mut self, p: &Prov, slice: TypeId) -> Prov {
        let mut out = p.clone();
        out.roots.alts.clear();
        if self.ast.types[slice].cq {
            out.writable = false;
        }
        for a in &p.roots.alts {
            let Some(r) = a.root else {
                out.roots.add_alt(RootAlt {
                    root: None,
                    exact: a.exact,
                    from: None,
                    slotread: false,
                    classread: false,
                    projected: false,
                });
                continue;
            };
            if !a.exact {
                out.roots.add_alt(RootAlt {
                    root: Some(r),
                    exact: false,
                    from: None,
                    slotread: false,
                    classread: false,
                    projected: false,
                });
                continue;
            }
            let h = if self.ast.vardefs[r].ty.is_none() {
                self.ast.vardefs[r].held_slice
            } else {
                None
            };
            if let Some(h_vd) = h {
                self.note_env_read(h_vd);
                let href = self.ast.vardefs[h_vd].ref_prov.clone();
                out.roots.add_roots(&href.roots);
                out.writable = out.writable && href.writable;
                out.byte_view = out.byte_view || href.byte_view;
                out.fresh_view = out.fresh_view || href.fresh_view;
                continue;
            }
            if let Some(rt) = self.ast.vardefs[r].ty
                && is_ref_or_slice(&self.ast.types[rt])
            {
                let v = self.ref_prov_of(r);
                out.roots.add_roots(&v.roots);
                out.writable = out.writable && v.writable;
                out.byte_view = out.byte_view || v.byte_view;
                out.fresh_view = out.fresh_view || v.fresh_view;
                continue;
            }
            if self.ast.vardefs[r].ty.is_none() {
                out.roots.add_alt(RootAlt {
                    root: Some(r),
                    exact: false,
                    from: Some(r),
                    slotread: false,
                    classread: false,
                    projected: false,
                });
                let cbv = self.ast.vardefs[r].content_byte_view;
                out.byte_view = out.byte_view || cbv;
                out.fresh_view = out.fresh_view || cbv;
                continue;
            }
            let mut lv = LVal {
                ty: Some(slice),
                isslot: true,
                ..Default::default()
            };
            lv.prov = p.clone();
            lv.prov.roots.set(Some(r), true, None, false);
            self.read_back_lval(&mut lv);
            out.roots.add_roots(&lv.prov.roots);
            out.byte_view = out.byte_view || lv.prov.byte_view;
        }
        out
    }

    pub fn bind_prov(&mut self, vd: VarDefId, p: &Prov) {
        self.ast.vardefs[vd].ref_prov = p.clone();
        self.ast.vardefs[vd].ref_prov.reached = None;
        if self.ast.vardefs[vd]
            .ty
            .is_none_or(|t| !carries_pool(&self.ast.types, &self.ast.types[t]))
        {
            self.ast.vardefs[vd].ref_prov.reusable = 0;
        }
        self.ast.vardefs[vd].ref_root_known = true;
        let mut floor = if p.roots.none() { 0 } else { self.scopes.len() };
        for a in &p.roots.alts {
            floor = floor.min(self.activation_floor(a.root));
        }
        self.note_fact(vd, floor);
    }

    pub fn bind_ref_provenance(&mut self, vd: VarDefId, v: &Val) {
        if v.isnull {
            return;
        }
        if v.none() {
            if self.ast.vardefs[vd].ref_root_known && self.ast.vardefs[vd].ref_prov.roots.unknown()
            {
                return;
            }
            self.ast.vardefs[vd].ref_prov.roots.set_unknown();
            self.ast.vardefs[vd].ref_root_known = true;
            self.note_fact(vd, 0);
            return;
        }
        self.bind_prov(vd, &v.prov);
    }

    pub fn bound_anywhere(&self, vd: VarDefId) -> bool {
        let is_global = self.ast.vardefs[vd].is_global;
        let is_var = self.ast.vardefs[vd].is_var;
        let Some(t) = self.ast.vardefs[vd].ty else {
            return false;
        };
        is_global
            && is_var
            && is_ref_or_slice(&self.ast.types[t])
            && !is_self_rel_ref(&self.ast.types[t])
    }

    pub fn global_var_read(&mut self, vd: VarDefId) -> Prov {
        let t = self.ast.vardefs[vd].ty.unwrap();
        let mut p = self.ast.vardefs[vd].ref_prov.clone();
        let mut self_roots = Roots::default();
        self_roots.set(Some(vd), true, None, false);
        let slotread = self.slot_readable(t);
        let rb = self.read_back_root(t, &self_roots, p.byte_view, None, slotread, false);
        p.roots.take_alts(&rb);
        for a in &mut p.roots.alts {
            a.slotread = slotread;
        }
        p
    }

    pub fn ref_prov_of(&mut self, vd: VarDefId) -> Prov {
        if self.bound_anywhere(vd) && self.cur_real_frame().spec.is_some() {
            return self.global_var_read(vd);
        }
        let mut p = self.ast.vardefs[vd].ref_prov.clone();
        if !self.ast.vardefs[vd].ref_root_known {
            if self.unbound_is_bottom() {
                p.roots.set_unknown();
                return p;
            }
            let optional = self.ast.vardefs[vd].ty.is_some_and(|t| {
                matches!(self.ast.types[t].kind, TypeKind::Ref { optional: true, .. })
            });
            let seen = !self.ast.vardefs[vd].is_global
                || !self.ast.vardefs[vd].is_var
                || self.ast.vardefs[vd].owner_spec == self.cur_real_frame().spec;
            if optional && seen {
                return p;
            }
            p.roots.set(Some(self.temproot), false, None, false);
        }
        if self.ast.vardefs[vd].is_global
            && let Some(t) = self.ast.vardefs[vd].ty
            && self.slot_readable(t)
        {
            for a in &mut p.roots.alts {
                a.slotread = true;
            }
        }
        if !self.ast.vardefs[vd].ref_root_known
            && let Some(t) = self.ast.vardefs[vd].ty
            && let TypeKind::Ref {
                sub,
                optional: true,
                ..
            } = self.ast.types[t].kind
        {
            let loaded = self.load_type(sub);
            let d = self.depth(Some(vd));
            let writable = !self.ast.types[t].cq;
            let cands = self.root_candidates(loaded, d, false, writable, true);
            if cands.any(|a| a.root.is_some()) {
                p.roots.alts = cands.alts;
            }
        }
        p
    }
}

impl<'a> TypeCheck<'a> {
    /// The path a diagnostic names for a reference parameter `v` to a
    /// struct when what is shrunk is one of its fields: the first other
    /// field that holds references (`s.refs`), else `v` itself.
    pub fn holder_field_path(&mut self, v: VarDefId, what: &str) -> String {
        let name = self.ast.vardefs[v].name.clone();
        let Some(t) = self.ast.vardefs[v].ty else {
            return name;
        };
        if !what.starts_with(&format!("{name}.")) {
            return name;
        }
        let TypeKind::Ref { sub, .. } = self.ast.types[t].kind else {
            return name;
        };
        if !matches!(self.ast.types[sub].kind, TypeKind::Struct { .. }) {
            return name;
        }
        for run in self.field_runs(sub) {
            for (f, ft) in run.fields.iter().zip(run.ftypes.iter()) {
                let path = format!("{name}.{}", f.name);
                if what == path || what.starts_with(&format!("{path}.")) {
                    continue;
                }
                if let Some(ft) = *ft
                    && self.holds_plain_ref(ft)
                {
                    return path;
                }
            }
        }
        name
    }

    /// Whether every binding of reference or slice variable `v` the program
    /// writes (`null`, a literal, or a path into another plain variable)
    /// avoids `root`: no same-depth rebinding can target it there (§5.1
    /// rule 3), whichever function, checked yet or not, makes it.
    fn bindings_avoid(&self, v: VarDefId, root: VarDefId) -> bool {
        let d = &self.ast.vardefs[v];
        let (vname, rname) = (d.name.clone(), self.ast.vardefs[root].name.clone());
        let Some(owner) = d.owner_spec.map(|s| self.ast.fnspecs[s].sf) else {
            return false;
        };
        let (lo, hi) = (
            self.ast.functions[owner].line,
            self.ast.functions[owner].end,
        );
        let within = |l: crate::diag::Line| {
            l.file_idx == lo.file_idx
                && (lo.line, lo.col) <= (l.line, l.col)
                && (l.line, l.col) <= (hi.line, hi.col)
        };
        // A path into a plain variable other than `root`, or null.
        let plain = |n: NodeId| -> bool {
            let mut b = n;
            loop {
                match &self.ast.nodes[b].kind {
                    NodeKind::NullLit | NodeKind::StrLit { .. } => return true,
                    NodeKind::Index { obj, .. } | NodeKind::Dot { obj, .. } => b = *obj,
                    NodeKind::Unary { expr, .. } => b = *expr,
                    NodeKind::Ident { name, .. } => {
                        return *name != rname
                            && b != n
                            && self.ast.nodes[b].vdef.is_none_or(|x| {
                                self.ast.vardefs[x]
                                    .ty
                                    .is_some_and(|t| !self.ast.types[t].is_ref_or_slice())
                            });
                    }
                    _ => return false,
                }
            }
        };
        self.ast.nodes.iter().all(|n| {
            if !within(n.line) {
                return true;
            }
            match &n.kind {
                NodeKind::Assign { lhs, rhs, .. }
                    if matches!(&self.ast.nodes[*lhs].kind, NodeKind::Ident { name, .. } if *name == vname) =>
                {
                    plain(*rhs)
                }
                NodeKind::VarDecl { names, inits, .. } if names.contains(&vname) => {
                    inits.iter().all(|&i| plain(i))
                }
                _ => true,
            }
        })
    }
}
