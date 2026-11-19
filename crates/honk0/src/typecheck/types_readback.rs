use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    /// A pool's type identity names its installation, not static storage.
    /// Inside a specialization, use its abstract root rather than a caller's
    /// concrete variable, so a cached result remains valid at other calls.
    fn pool_readback_root(&mut self, pool: VarDefId) -> VarDefId {
        if self.frames.is_empty() {
            return pool;
        }
        let frame = self.cur_real_frame();
        let (spec, base) = (frame.spec, frame.varbase);
        if let Some(spec) = spec {
            for root in self.ast.fnspecs[spec].class_roots.clone() {
                if root != usize::MAX && self.pools_of(Some(root)).contains(&pool) {
                    return root;
                }
            }
        }
        let name = &self.ast.vardefs[pool].name;
        if let Some(local) = self
            .ast
            .surface
            .borrowed_pools
            .iter()
            .find(|(_, global)| *global == name)
            .map(|(local, _)| local)
        {
            for &v in self.vars[base..].iter().rev() {
                let binding = &self.ast.vardefs[v];
                if binding.name == *local
                    && binding.ref_prov.roots.exact()
                    && let Some(root) = binding.ref_prov.roots.root(&self.ast.vardefs)
                {
                    return root;
                }
            }
        }
        pool
    }

    pub fn temp_contents(&mut self, v: &Val, contents: &mut ReadBack) -> bool {
        let r = v.root(&self.ast.vardefs);
        let is_temp = r.is_some_and(|id| self.ast.vardefs[id].is_temp);
        let is_ref =
            v.ty.is_some_and(|t| crate::ast::types::is_ref_or_slice(&self.ast.types[t]));
        if !is_temp || is_ref {
            return false;
        }
        contents.roots = self.contents_of(v);
        contents.from = v.holderfrom;
        true
    }

    pub fn read_back_root(
        &mut self,
        rt: TypeId,
        container: &Roots,
        byteview: bool,
        contents: Option<&ReadBack>,
        slotread: bool,
        inplace: bool,
    ) -> Roots {
        let mut out = Roots::default();
        if container.unknown {
            out.unknown = true;
            return out;
        }
        let relative = crate::ast::types::is_rel_ref(&self.ast.types[rt]);
        if let Some(contents) = contents
            && !relative
        {
            let has_temp = container.any(|a| a.root.is_some_and(|r| self.ast.vardefs[r].is_temp));
            if has_temp {
                return contents.roots.clone();
            }
        }
        if relative && let TypeKind::Ref { pool: Some(p), .. } = self.ast.types[rt].kind {
            let root = self.pool_readback_root(p);
            out.set(Some(root), true, None, false);
            return out;
        }
        let of_opt = if crate::ast::types::is_ref_or_slice(&self.ast.types[rt]) {
            Some(self.pointee_of(rt))
        } else {
            None
        };
        let container_alts = container.alts.clone();
        for c in container_alts {
            let croot = c.root;
            let from = if c.exact { croot } else { None };
            let classread = from.is_some() && self.is_class_root(croot);
            if let Some(cr) = croot
                && !self.ast.vardefs[cr].is_global
                && self.ast.vardefs[cr].contents.unknown
            {
                out.unknown = true;
                continue;
            }
            if byteview {
                if let Some(cr) = croot
                    && from.is_some()
                    && !self.ast.vardefs[cr].is_global
                    && !self.ast.vardefs[cr].contents.none()
                {
                    let alts = self.ast.vardefs[cr].contents.alts.clone();
                    for a in alts {
                        out.add_alt(RootAlt {
                            root: a.root,
                            exact: false,
                            from,
                            ..Default::default()
                        });
                    }
                    continue;
                }
                out.add_alt(RootAlt {
                    root: croot,
                    exact: false,
                    from,
                    slotread: false,
                    classread,
                    projected: false,
                });
                continue;
            }
            if relative {
                out.add_alt(RootAlt {
                    root: croot,
                    exact: c.exact,
                    from: None,
                    slotread: false,
                    classread: false,
                    projected: c.projected,
                });
                continue;
            }
            let Some(of) = of_opt else {
                out.add_alt(RootAlt {
                    root: croot,
                    exact: false,
                    ..Default::default()
                });
                continue;
            };
            let Some(cr) = croot else {
                out.add_alt(RootAlt {
                    root: None,
                    exact: false,
                    ..Default::default()
                });
                continue;
            };
            if self.ast.vardefs[cr].is_temp {
                out.add_alt(RootAlt {
                    root: Some(cr),
                    exact: false,
                    ..Default::default()
                });
                continue;
            }
            let global = self.ast.vardefs[cr].is_global;
            if c.exact
                && inplace
                && let Some(hh) = self.ast.vardefs[cr].held_holder
            {
                self.note_env_read(hh);
                if self.contents_read_back(hh, of, &mut out) {
                    continue;
                }
            }
            let cur_spec = self.cur_real_frame().spec;
            if !global && (!c.exact || self.ast.vardefs[cr].owner_spec != cur_spec) {
                if c.exact
                    && inplace
                    && self.ast.vardefs[cr].ty.is_some()
                    && !self.ast.vardefs[cr].is_temp
                    && self.ast.vardefs[cr].owner_spec.is_some()
                    && self.outer_local(cr)
                    && self.contents_read_back(cr, of, &mut out)
                {
                    continue;
                }
                if self.class_of(of) == SizeClass::Root
                    && self.is_class_root(Some(cr))
                    && self.ast.vardefs[cr].component_owner.is_some()
                {
                    let mut base = cr;
                    while let Some(parent) = self.ast.vardefs[base].component_owner {
                        base = parent;
                    }
                    out.add_alt(RootAlt {
                        root: Some(base),
                        exact: false,
                        from,
                        ..Default::default()
                    });
                    continue;
                }
                out.add_alt(RootAlt {
                    root: Some(cr),
                    exact: false,
                    from,
                    slotread: false,
                    classread,
                    projected: false,
                });
                continue;
            }
            if !global && inplace && self.contents_read_back(cr, of, &mut out) {
                continue;
            }
            let cq = self.ast.types[rt].cq;
            let is_ref = matches!(self.ast.types[rt].kind, TypeKind::Ref { .. });
            let depth = self.ast.vardefs[cr].depth;
            let mut cands = self.root_candidates(of, depth, global, !cq, is_ref);
            if slotread {
                let mut to_remove = Vec::new();
                for (idx, a) in cands.alts.iter().enumerate() {
                    if a.exact
                        && let Some(r) = a.root
                        && self.grow_shrink_can_hold(r, Some(of))
                    {
                        to_remove.push(idx);
                    }
                }
                for idx in to_remove.into_iter().rev() {
                    cands.alts.remove(idx);
                }
            }
            if cands.none() {
                out.add_alt(RootAlt {
                    root: Some(cr),
                    exact: false,
                    from,
                    ..Default::default()
                });
                continue;
            }
            for a in cands.alts {
                out.add_alt(RootAlt {
                    root: a.root,
                    exact: a.exact,
                    from,
                    ..Default::default()
                });
            }
        }
        out
    }

    pub fn contents_read_back(&mut self, h: VarDefId, of: TypeId, out: &mut Roots) -> bool {
        let Some(ht) = self.ast.vardefs[h].ty else {
            return false;
        };
        if crate::ast::types::is_ref_or_slice(&self.ast.types[ht])
            && self.ast.vardefs[h].component_owner.is_none()
        {
            return false;
        }
        let mut r = Roots::default();
        let mut known = false;
        let alts = self.ast.vardefs[h].contents.alts.clone();
        for a in alts {
            if a.classread {
                r.add_alt(RootAlt {
                    root: a.root,
                    exact: false,
                    from: Some(h),
                    slotread: false,
                    classread: true,
                    projected: false,
                });
            } else if a.root.is_none() {
                r.add_alt(RootAlt {
                    root: None,
                    exact: a.exact,
                    from: None,
                    slotread: false,
                    classread: false,
                    projected: false,
                });
            } else if a.exact {
                let r_root = a.root.unwrap();
                let should_add = if let Some(rty) = self.ast.vardefs[r_root].ty {
                    let lt = self.load_type(rty);
                    self.can_contain(lt, of)
                } else {
                    true
                };
                if should_add {
                    r.add_alt(RootAlt {
                        root: Some(r_root),
                        exact: true,
                        from: Some(h),
                        slotread: false,
                        classread: false,
                        projected: false,
                    });
                }
            } else if self.is_class_root(a.root) {
                r.add_alt(RootAlt {
                    root: a.root,
                    exact: false,
                    from: Some(h),
                    slotread: false,
                    classread: false,
                    projected: false,
                });
            } else {
                return false;
            }
            known = known || a.classread || a.exact || self.is_class_root(a.root);
        }
        if !known {
            return false;
        }
        out.add_roots(&r);
        true
    }

    pub fn read_back_why(&self, r: &Roots) -> String {
        let Some(from) = r.from(&self.ast.vardefs) else {
            return String::new();
        };
        let n = r.alts.len();
        let from_name = &self.ast.vardefs[from].name;
        let mut s = format!("it was read out of {from_name} and may point into ");
        for (i, a) in r.alts.iter().enumerate() {
            if i > 0 {
                if i + 1 == n {
                    s.push_str(" or ");
                } else {
                    s.push_str(", ");
                }
            }
            let Some(aroot) = a.root else {
                if a.exact {
                    s.push_str("static data");
                } else {
                    s.push_str("any global");
                }
                continue;
            };
            if !a.exact
                && self.ast.vardefs[aroot].ty.is_none()
                && !self.ast.vardefs[aroot].is_global
            {
                s.push_str("the caller's storage behind ");
            }
            s.push_str(&self.ast.vardefs[aroot].name);
        }
        s
    }

    pub fn holds_by_value(&mut self, t: TypeId, of: TypeId, open: &mut Vec<TypeId>) -> bool {
        if self.type_eq(t, of) {
            return true;
        }
        for &o in open.iter() {
            if self.type_eq(o, t) {
                return false;
            }
        }
        open.push(t);
        let holds = match self.ast.types[t].kind {
            TypeKind::Array { sub, .. } => self.holds_by_value(sub, of, open),
            _ => self.any_field(t, |tc, ft| tc.holds_by_value(ft, of, open)),
        };
        open.pop();
        holds
    }

    pub fn elem_array_places(&mut self, t: TypeId, of: TypeId) -> i32 {
        let mut open = Vec::new();
        if self.type_eq(t, of) {
            return 2;
        }
        if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            if !self.type_eq(sub, of) {
                return if self.holds_by_value(sub, of, &mut open) {
                    2
                } else {
                    0
                };
            }
            return if self.any_field(of, |tc, ft| tc.holds_by_value(ft, of, &mut open)) {
                2
            } else {
                1
            };
        }
        let mut n = 0;
        self.each_field(t, |tc, ft| {
            let places = tc.elem_array_places(ft, of);
            n = std::cmp::min(2, n + places);
        });
        n
    }

    pub fn one_array_of(&mut self, r: VarDefId, elem: TypeId) -> bool {
        if let Some(ty) = self.ast.vardefs[r].ty {
            return self.elem_array_places(ty, elem) == 1;
        }
        let onearray = self.ast.vardefs[r].one_array.clone();
        for e in onearray {
            if self.type_eq(e, elem) {
                return true;
            }
        }
        false
    }

    pub fn array_elems_reached(
        &mut self,
        t: TypeId,
        out: &mut Vec<TypeId>,
        open: &mut Vec<TypeId>,
    ) {
        for &o in open.iter() {
            if self.type_eq(o, t) {
                return;
            }
        }
        open.push(t);
        match self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => {
                let lt = self.load_type(sub);
                self.array_elems_reached(lt, out, open);
            }
            TypeKind::Slice { sub } => {
                self.array_elems_reached(sub, out, open);
            }
            TypeKind::Array { sub, .. } => {
                let mut seen = false;
                for &e in out.iter() {
                    if self.type_eq(e, sub) {
                        seen = true;
                        break;
                    }
                }
                if !seen {
                    out.push(sub);
                }
                self.array_elems_reached(sub, out, open);
            }
            _ => {
                self.each_field(t, |tc, ft| {
                    tc.array_elems_reached(ft, out, open);
                });
            }
        }
        // `open` keeps every type visited, not only the current path: `out`
        // is a union, so a type shared by several fields is walked once.
    }

    pub fn append_array_elems_reached(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        if self.typesbuilding > 0 || !self.stabletypes.ready(self.ast, Some(t)) {
            let mut open = Vec::new();
            self.array_elems_reached(t, out, &mut open);
            return;
        }
        let mut root = t;
        while matches!(
            self.ast.types[root].kind,
            TypeKind::Ref { .. } | TypeKind::Slice { .. }
        ) {
            root = match self.ast.types[root].kind {
                TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } => sub,
                _ => unreachable!(),
            };
        }
        let key = if let TypeKind::Struct {
            inst: Some(inst_id),
            ..
        } = self.ast.types[root].kind
        {
            (true, inst_id)
        } else {
            (false, t)
        };
        if !self.arrayelements.contains_key(&key) {
            let mut elems = Vec::new();
            let mut open = Vec::new();
            self.array_elems_reached(t, &mut elems, &mut open);
            self.arrayelements.insert(key, elems);
        }
        let cached = self.arrayelements.get(&key).unwrap().clone();
        if out.is_empty() {
            *out = cached;
            return;
        }
        for e in cached {
            let mut found = false;
            for &x in out.iter() {
                if self.type_eq(x, e) {
                    found = true;
                    break;
                }
            }
            if !found {
                out.push(e);
            }
        }
    }

    pub fn rooted_at_receiver(&mut self, rv: &Val, av: &Val, elem: TypeId) -> bool {
        if !av.exact() || !rv.exact() {
            return false;
        }
        let recvroot = rv.root(&self.ast.vardefs);
        let aroot = av.root(&self.ast.vardefs);
        if aroot != recvroot && !self.same_pool_root(aroot, recvroot) {
            return false;
        }
        let Some(r) = recvroot else { return false };
        self.one_array_of(r, elem)
    }

    pub fn library_param_arg(&self, root: Option<VarDefId>) -> String {
        let Some(root) = root else {
            return String::new();
        };
        let f = self.cur_real_frame();
        let (Some(spec), Some(call), Some(sf)) = (f.spec, f.call, f.sf) else {
            return String::new();
        };
        if !self.ast.stdlib_file(self.ast.functions[sf].line.file_idx) {
            return String::new();
        }
        let mut an = Vec::new();
        if let NodeKind::Call { callee, args, .. } = &self.ast.nodes[call].kind {
            if let NodeKind::Dot { obj, .. } = self.ast.nodes[*callee].kind {
                an.push(obj);
            }
            an.extend(args.iter().copied());
        }
        while let Some(&last) = an.last() {
            if let Some(et) = self.ast.nodes[last].expr_type
                && matches!(self.ast.types[et].kind, TypeKind::Fn { .. })
            {
                an.pop();
                continue;
            }
            break;
        }
        let params = &self.ast.fnspecs[spec].params;
        for (p, &vd) in params.iter().enumerate() {
            if p < an.len()
                && self.ast.vardefs[vd].ref_prov.roots.root(&self.ast.vardefs) == Some(root)
            {
                return self.expr_str(an[p]);
            }
        }
        String::new()
    }

    pub fn check_rooted_at_receiver(
        &mut self,
        c: NodeId,
        op: &str,
        (rv, av): (&Val, &Val),
        elem: TypeId,
        (what, sec): (&str, &str),
    ) {
        if self.rooted_at_receiver(rv, av, elem) {
            return;
        }
        if av.none() || rv.none() {
            return;
        }
        let av_root = av.root(&self.ast.vardefs);
        let rv_root = rv.root(&self.ast.vardefs);
        let why = if av.exact() {
            String::new()
        } else {
            self.read_back_why(av.as_roots())
        };
        let root_str = av_root.map_or("static data", |r| self.ast.vardefs[r].name.as_str());
        let shared = av.exact() && rv.exact() && av_root.is_some() && av_root == rv_root;
        let arg = if av.exact() {
            self.library_param_arg(av_root)
        } else {
            String::new()
        };
        let reason = if !why.is_empty() {
            why
        } else if !arg.is_empty() {
            let sf_name = self
                .cur_real_frame()
                .sf
                .map_or("", |sf| &self.ast.functions[sf].name);
            format!("this one is {arg}, which {sf_name} takes as a parameter, from any root")
        } else if !av.exact() {
            format!("this one's root is not known exactly, only that it outlives {root_str}")
        } else if shared {
            let r = av_root.unwrap();
            let behind = if self.ast.vardefs[r].ty.is_some() {
                ""
            } else {
                "the caller's storage behind "
            };
            let ts = self.type_str(elem);
            format!(
                "this one is rooted at {behind}{root_str}, which may hold {ts} values outside that array"
            )
        } else {
            format!("this one is rooted at {root_str}")
        };
        self.error(
            c,
            format!(".{op} needs {what} rooted at the array itself ({sec}); {reason}"),
        );
    }
}
