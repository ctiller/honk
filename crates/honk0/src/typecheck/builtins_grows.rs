use crate::ast::*;
use crate::clone::walk::run_children;

use super::state::*;

pub struct ReachesBuiltQuery {
    pub built: VarDefId,
    pub exact: bool,
    pub lval: NodeId,
    pub target: TypeId,
    pub arr: Option<TypeId>,
}

type BuiltReadReport = (NodeId, Alias, Option<VarDefId>, VarDefId, String, String);

impl<'a> TypeCheck<'a> {
    pub fn built_in_place(&mut self, elem: TypeId) -> bool {
        self.class_of(elem) != SizeClass::Fixed
            || (!matches!(self.ast.types[elem].kind, TypeKind::Ref { .. })
                && self.has_rel_ref_t(elem, true))
    }

    pub fn appended_run(&mut self, elem: TypeId, al: NodeId) -> TypeId {
        let line = self.ast.nodes[al].line;
        if self.class_of(elem) != SizeClass::Fixed {
            return self.ast.array_of(elem, ArrayKind::Var, line, 0);
        }
        let n = match &self.ast.nodes[al].kind {
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                ..
            } => {
                if fill_val.is_some() {
                    self.fill_count(fill_count.unwrap())
                } else {
                    elems.len() as i64
                }
            }
            _ => 0,
        };
        self.ast.array_of(elem, ArrayKind::Fixed, line, n.max(0))
    }

    pub fn appended_copies(&mut self, an: NodeId, av: &Val, elem: TypeId, rv: &Val) {
        if self.has_rel_ref_t(elem, false) {
            let expr_str = self.expr_str(an);
            let type_str = self.type_str(elem);
            self.error(an, format!(
                ".append copies the elements of {expr_str}: copying a value of type {type_str}, which contains self-relative references, is not supported; append an array literal, which constructs them in place"
            ));
        }
        if !self.holds_plain_ref(elem) {
            return;
        }
        let mut ev = av.clone();
        if av.ty.is_some_and(|t| is_ref_or_slice(&self.ast.types[t])) {
            let lv = LVal {
                prov: av.prov.clone(),
                ty: Some(elem),
                fromstorage: true,
                isslot: true,
                ..Default::default()
            };
            ev = self.container_read(lv);
        }
        let saved_curdst = self.curdst.clone();
        self.curdst = Dest::from_roots(rv.prov.roots.clone(), false, rv.prov.reached);
        let ev_ty = ev.ty.unwrap();
        self.must_fit(&mut ev, an, ev_ty);
        self.curdst = saved_curdst;
    }

    pub fn may_alias_roots(
        &self,
        a: Option<VarDefId>,
        aexact: bool,
        b: Option<VarDefId>,
        bexact: bool,
    ) -> Alias {
        self.may_alias_roots_in(a, aexact, b, bexact, self.cur_real_frame().spec)
    }

    pub fn may_alias_roots_in(
        &self,
        a: Option<VarDefId>,
        aexact: bool,
        b: Option<VarDefId>,
        bexact: bool,
        current: Option<FnSpecId>,
    ) -> Alias {
        let (Some(va), Some(vb)) = (a, b) else {
            return Alias::No;
        };
        if self.is_temp(a) || self.is_temp(b) {
            return Alias::No;
        }
        if va == vb {
            return Alias::Yes;
        }
        let (da, db) = (&self.ast.vardefs[va], &self.ast.vardefs[vb]);
        if aexact
            && bexact
            && da.component_owner.is_some()
            && da.component_owner == db.component_owner
            && da.component_field != db.component_field
            && da.component_base.is_some()
            && da.component_base == db.component_base
        {
            return Alias::No;
        }
        let isclass = |d: &VarDef| d.ty.is_none();
        let own = |d: &VarDef, exact: bool| {
            exact && d.ty.is_some() && !d.is_global && d.owner_spec == current
        };
        if isclass(da) || isclass(db) {
            if own(da, aexact) || own(db, bexact) {
                return Alias::No;
            }
            return if isclass(da) && isclass(db) {
                Alias::Defer
            } else {
                Alias::Yes
            };
        }
        let (dep_a, dep_b) = (self.depth(a), self.depth(b));
        if !aexact && dep_a >= dep_b {
            return Alias::Yes;
        }
        if !bexact && dep_b >= dep_a {
            return Alias::Yes;
        }
        Alias::No
    }

    pub fn sole_resizable_in(&mut self, t: TypeId) -> Option<TypeId> {
        if self.class_of(t) != SizeClass::Resizable {
            return None;
        }
        if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
            return Some(t);
        }
        let mut arr: Option<TypeId> = None;
        let mut conflict = false;
        self.any_field(t, |tc, ft| {
            if tc.class_of(ft) != SizeClass::Resizable {
                return false;
            }
            let a = tc.sole_resizable_in(ft);
            match (a, arr) {
                (None, _) => {
                    conflict = true;
                    true
                }
                (Some(at), Some(prev)) if !tc.type_eq(at, prev) => {
                    conflict = true;
                    true
                }
                (Some(at), _) => {
                    arr = Some(at);
                    false
                }
            }
        });
        if conflict { None } else { arr }
    }

    pub fn may_hold_built(&mut self, y: TypeId, lval: NodeId, target: TypeId) -> bool {
        let mut cur_target = Some(target);
        while let Some(t) = cur_target {
            let loaded_y = self.load_type(y);
            if self.type_eq(y, t) || self.type_eq(loaded_y, t) {
                return true;
            }
            if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
                break;
            }
            let mut next = None;
            self.any_field(t, |tc, ft| {
                if tc.resizable_array_in(ft).is_some() {
                    next = Some(ft);
                    true
                } else {
                    false
                }
            });
            cur_target = next;
        }

        if let Some(et) = self.ast.nodes[lval].expr_type
            && matches!(self.ast.types[et].kind, TypeKind::Ref { .. })
        {
            return self.can_contain(y, target);
        }

        if let NodeKind::Dot { obj, .. } = self.ast.nodes[lval].kind {
            let h = self.ast.nodes[obj].expr_type.map(|mut ot| {
                if let TypeKind::Ref { sub, .. } = self.ast.types[ot].kind {
                    ot = sub;
                }
                ot
            });
            return h.is_none_or(|ht| self.can_contain(y, ht));
        }

        if let NodeKind::Ident { .. } = self.ast.nodes[lval].kind
            && let Some(vd) = self.ast.nodes[lval].vdef
            && let Some(vt) = self.ast.vardefs[vd].ty
            && !matches!(self.ast.types[vt].kind, TypeKind::Ref { .. })
        {
            return false;
        }

        self.can_contain(y, target)
    }

    pub fn reaches_built(
        &mut self,
        v: VarDefId,
        query: ReachesBuiltQuery,
        root: &mut Option<VarDefId>,
    ) -> Alias {
        let ReachesBuiltQuery {
            built,
            exact,
            lval,
            target,
            arr,
        } = query;
        let Some(t) = self.ast.vardefs[v].ty else {
            return Alias::No;
        };
        if matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
            || is_rel_ref(&self.ast.types[t])
        {
            return Alias::No;
        }
        let isref = matches!(self.ast.types[t].kind, TypeKind::Ref { .. });
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
            if !self.may_hold_built(sub, lval, target) {
                return Alias::No;
            }
        } else if arr.is_some_and(|a| !self.can_contain(t, a)) {
            return Alias::No;
        }

        let roots = if isref {
            self.ref_roots_of(v)
        } else {
            Self::roots_of(Some(v))
        };
        let mut worst = Alias::No;
        for a in &roots.alts {
            let may = self.may_alias_roots(a.root, a.exact, Some(built), exact);
            if may == Alias::No {
                continue;
            }
            if worst == Alias::No || may == Alias::Yes {
                *root = a.root;
            }
            worst = if may == Alias::Yes || worst == Alias::Yes {
                Alias::Yes
            } else {
                Alias::Defer
            };
        }
        worst
    }

    pub fn check_built_uses(
        &mut self,
        rhs: NodeId,
        lval: NodeId,
        target: TypeId,
        built: &Roots,
        arr: Option<TypeId>,
    ) {
        if built.root(&self.ast.vardefs).is_none() || self.is_temp(built.root(&self.ast.vardefs)) {
            return;
        }
        let what = self.expr_str(lval);
        let mut base = lval;
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[base].kind {
            base = obj;
        }
        let lvvar = self.ast.nodes[base].vdef;
        let reports = std::cell::RefCell::new(Vec::<BuiltReadReport>::new());

        self.each_use(
            rhs,
            &mut |tc, v, path| {
                if tc.fields_apart(path, lval, target) {
                    return;
                }
                let id_base = tc.find_ident_base(path);
                for b in &built.alts {
                    let Some(b_root) = b.root else { continue };
                    if tc.is_temp(Some(b_root)) || tc.captures_apart(v, b_root) {
                        continue;
                    }
                    let mut root = None;
                    let may = tc.reaches_built(
                        v,
                        ReachesBuiltQuery {
                            built: b_root,
                            exact: b.exact,
                            lval,
                            target,
                            arr,
                        },
                        &mut root,
                    );
                    if may == Alias::No {
                        continue;
                    }
                    let refers = tc.ast.vardefs[v].ty.is_some_and(|vt| {
                        matches!(tc.ast.types[vt].kind, TypeKind::Ref { .. }) && Some(v) != lvvar
                    });
                    // A field of the assigned variable that is a reference.
                    let path_refers = path != id_base
                        && tc.ast.nodes[path]
                            .expr_type
                            .is_some_and(|t| matches!(tc.ast.types[t].kind, TypeKind::Ref { .. }));
                    let why = if refers {
                        format!("{} may refer to {what}", tc.ast.vardefs[v].name)
                    } else if path_refers {
                        format!("{} may refer to {what}", tc.expr_str(path))
                    } else {
                        String::new()
                    };
                    reports.borrow_mut().push((
                        id_base,
                        may,
                        root,
                        b_root,
                        format!("use {}", tc.expr_str(path)),
                        why,
                    ));
                }
                if path != id_base {
                    tc.check_built_read(
                        path,
                        lval,
                        target,
                        built,
                        &what,
                        &mut reports.borrow_mut(),
                    );
                }
            },
            &mut |tc, sp, call_node, _args| {
                let mut named = Vec::new();
                let pending = tc.named_paths_outside(sp, &mut named);
                let sp_name = tc.ast.functions[tc.ast.fnspecs[sp].sf].name.clone();
                for (v, path) in named {
                    if path.is_some_and(|p| {
                        tc.value_field_path(p)
                            && tc.value_field_path(lval)
                            && tc.fields_apart(p, lval, target)
                    }) {
                        continue;
                    }
                    // A whole-owner use reaches all its components. Projected
                    // sibling reads were proved disjoint above.
                    let vars: Vec<_> = std::iter::once(v)
                        .chain(tc.ast.vardefs[v].components.iter().copied())
                        .collect();
                    for v in vars {
                        for b in &built.alts {
                            let Some(b_root) = b.root else { continue };
                            if tc.is_temp(Some(b_root)) || tc.captures_apart(v, b_root) {
                                continue;
                            }
                            let mut root = None;
                            let may = tc.reaches_built(
                                v,
                                ReachesBuiltQuery {
                                    built: b_root,
                                    exact: b.exact,
                                    lval,
                                    target,
                                    arr,
                                },
                                &mut root,
                            );
                            if may == Alias::No {
                                continue;
                            }
                            let refers = tc.ast.vardefs[v].ty.is_some_and(|vt| {
                                matches!(tc.ast.types[vt].kind, TypeKind::Ref { .. })
                                    && Some(v) != lvvar
                            });
                            let v_name = &tc.ast.vardefs[v].name;
                            let via = if pending {
                                format!("{sp_name}, still being checked, may use {v_name}")
                            } else {
                                format!("{sp_name} uses {v_name}")
                            };
                            let why = if refers {
                                format!("{via}, which may refer to {what}")
                            } else {
                                via
                            };
                            reports.borrow_mut().push((
                                call_node,
                                may,
                                root,
                                b_root,
                                format!("call {sp_name}"),
                                why,
                            ));
                        }
                    }
                }
            },
        );

        for (at, may, root, b, how, why) in reports.into_inner() {
            let reason = if why.is_empty() {
                String::new()
            } else {
                format!("{why}, and ")
            };
            let msg = format!(
                "cannot {how} in the value assigned to {what}: {reason}that value is built over the old contents of {what} (§4.4); build it in a variable of its own, and assign copy() of that"
            );
            if may == Alias::Yes {
                self.error(at, msg.clone());
            }
            if let Some(r) = root {
                self.growconflicts.push(GrowConflict {
                    at,
                    spec: self.cur_real_frame().spec,
                    grown: r,
                    built: b,
                    msg,
                });
            }
        }
    }

    fn find_ident_base(&self, mut n: NodeId) -> NodeId {
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
            if self.ast.nodes[n].field_idx < 0 {
                break;
            }
            n = obj;
        }
        n
    }

    fn check_built_read(
        &mut self,
        path: NodeId,
        lval: NodeId,
        target: TypeId,
        built: &Roots,
        what: &str,
        reports: &mut Vec<BuiltReadReport>,
    ) {
        let base = self.find_ident_base(path);
        let Some(v) = self.ast.nodes[base].vdef else {
            return;
        };
        let Some(v_ty) = self.ast.vardefs[v].ty else {
            return;
        };
        let mut vt = None;
        if let NodeKind::Dot { obj, .. } = self.ast.nodes[path].kind
            && self.ast.nodes[path].field_idx >= 0
            && let Some(ot) = self.ast.nodes[obj].expr_type
        {
            let plain_ot = if let TypeKind::Ref { sub, .. } = self.ast.types[ot].kind {
                sub
            } else {
                ot
            };
            if let TypeKind::Struct {
                inst: Some(inst_id),
                ..
            } = self.ast.types[plain_ot].kind
            {
                let fi = self.ast.nodes[path].field_idx as usize;
                vt = self.ast.structinsts[inst_id]
                    .ftypes
                    .get(fi)
                    .and_then(|x| *x);
            }
        }
        let Some(field_ty) = vt else { return };
        let mut reached = Vec::new();
        self.reached_through_refs(field_ty, &mut reached);
        if !reached
            .iter()
            .any(|&y| self.may_hold_built(y, lval, target))
        {
            return;
        }

        let at_roots = if is_ref_or_slice(&self.ast.types[v_ty]) {
            Self::bounds(&self.ref_roots_of(v))
        } else if !self.ast.vardefs[v].is_global && !self.ast.vardefs[v].contents.unknown {
            self.ast.vardefs[v].contents.clone()
        } else {
            Self::bounds(&Self::roots_of(Some(v)))
        };

        for b in &built.alts {
            let Some(b_root) = b.root else { continue };
            if self.is_temp(Some(b_root)) {
                continue;
            }
            for a in &at_roots.alts {
                let may = self.may_alias_roots(a.root, a.exact, Some(b_root), b.exact);
                if may == Alias::No {
                    continue;
                }
                let p_str = self.expr_str(path);
                reports.push((
                    base,
                    may,
                    a.root,
                    b_root,
                    format!("use {p_str}"),
                    format!("{p_str} may refer to {what}"),
                ));
                break;
            }
        }
    }

    pub fn each_use<
        F: FnMut(&mut Self, VarDefId, NodeId),
        G: FnMut(&mut Self, FnSpecId, NodeId, &[Val]),
    >(
        &mut self,
        n: NodeId,
        named: &mut F,
        called: &mut G,
    ) {
        let mut worklist = vec![n];
        while let Some(curr) = worklist.pop() {
            if let NodeKind::Assign {
                op: TType::DotAssign,
                lhs,
                rhs,
            } = self.ast.nodes[curr].kind
                && matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. })
            {
                worklist.push(rhs);
                continue;
            }
            let mut base = curr;
            while let NodeKind::Dot { obj, .. } = self.ast.nodes[base].kind {
                if self.ast.nodes[base].field_idx < 0 {
                    break;
                }
                base = obj;
            }
            if let NodeKind::Ident { .. } = self.ast.nodes[base].kind
                && let Some(vdef) = self.ast.nodes[base].vdef
            {
                named(self, vdef, curr);
                if base != curr {
                    continue;
                }
            }
            if matches!(self.ast.nodes[curr].kind, NodeKind::Call { .. })
                && let Some(ci) = &self.ast.nodes[curr].call_info
            {
                let mut targets = Vec::new();
                if let Some(spec) = ci.spec {
                    targets.push(spec);
                }
                targets.extend(&ci.dispatch);
                targets.extend(ci.fmt_specs.iter().map(|&(_, fs)| fs));
                for sp in targets {
                    called(self, sp, curr, &[]);
                }
            }
            let start = worklist.len();
            run_children(self.ast, curr, |ch| worklist.push(ch));
            worklist[start..].reverse();
        }
    }

    fn value_field_path(&self, mut n: NodeId) -> bool {
        // A field dereference can leave the owner's storage. Keep those
        // captures in the root analysis instead of proving them disjoint
        // from the final field's type alone.
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
            let Some(t) = self.ast.nodes[n].expr_type else {
                return false;
            };
            if matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) {
                return false;
            }
            n = obj;
        }
        matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. })
    }

    pub fn fields_apart(&mut self, use_node: NodeId, lval: NodeId, target: TypeId) -> bool {
        let mut uf = Vec::new();
        let mut lf = Vec::new();
        let (Some(vu), Some(vl)) = (
            self.collect_dot_path(use_node, &mut uf),
            self.collect_dot_path(lval, &mut lf),
        ) else {
            return false;
        };
        if vu != vl {
            return false;
        }

        let n = uf.len().min(lf.len());
        for i in 1..=n {
            let (u_dot, l_dot) = (uf[uf.len() - i], lf[lf.len() - i]);
            if self.ast.nodes[u_dot].field_idx == self.ast.nodes[l_dot].field_idx {
                continue;
            }

            let NodeKind::Dot { obj, .. } = self.ast.nodes[uf[0]].kind else {
                return false;
            };
            let Some(ot) = self.ast.nodes[obj].expr_type else {
                return false;
            };
            let plain_ot = if let TypeKind::Ref { sub, .. } = self.ast.types[ot].kind {
                sub
            } else {
                ot
            };
            let TypeKind::Struct { inst: Some(si), .. } = self.ast.types[plain_ot].kind else {
                return false;
            };
            let fi = self.ast.nodes[uf[0]].field_idx as usize;
            let Some(ft) = self.ast.structinsts[si].ftypes.get(fi).and_then(|x| *x) else {
                return false;
            };

            if let Some(lety) = self.ast.nodes[lval].expr_type
                && matches!(self.ast.types[lety].kind, TypeKind::Ref { .. })
                && self.can_contain(ft, target)
            {
                return false;
            }
            if self.ast.structinsts[si].flat {
                return true;
            }
            let mut reached = Vec::new();
            self.reached_through_refs(ft, &mut reached);
            for y in reached {
                if self.may_hold_built(y, lval, target) {
                    return false;
                }
            }
            return true;
        }
        false
    }

    fn collect_dot_path(&self, mut n: NodeId, fields: &mut Vec<NodeId>) -> Option<VarDefId> {
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[n].kind {
            if self.ast.nodes[n].field_idx < 0 {
                return None;
            }
            fields.push(n);
            n = obj;
        }
        if let NodeKind::Ident { .. } = self.ast.nodes[n].kind {
            self.ast.nodes[n].vdef
        } else {
            None
        }
    }

    pub fn elem_arg(&mut self, n: &mut NodeId, elem: TypeId, rv: &mut Val, fill: bool) {
        let saved_constslot = self.constslot;
        self.constslot = true;
        let orig = *n;
        let mut d = Dest::from_roots(rv.prov.roots.clone(), false, rv.prov.reached);
        d.fill = fill;
        let v = self.check_value_at(n, Some(elem), d, true);
        self.judge_cast_at(orig, Some(elem), &v);
        self.constslot = saved_constslot;
    }
}
