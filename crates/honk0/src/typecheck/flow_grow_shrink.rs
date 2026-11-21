use crate::ast::*;
use crate::token::ArrayKind;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn type_contains_grow_shrink(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Array { akind, .. } => *akind == ArrayKind::GrowShrink,
            TypeKind::Struct {
                inst: Some(inst_id),
                ..
            } => {
                if self.ast.structinsts[*inst_id].sclass == SizeClass::Root {
                    return false;
                }
                self.ast.structinsts[*inst_id]
                    .ftypes
                    .iter()
                    .filter_map(|&f| f)
                    .any(|ft| self.type_contains_grow_shrink(ft))
            }
            TypeKind::Variant {
                adt,
                variant: Some(v_idx),
                ..
            } => {
                if let TypeKind::Enum {
                    inst: Some(e_inst), ..
                } = &self.ast.types[*adt].kind
                {
                    let ei = &self.ast.enuminsts[*e_inst];
                    if ei.var_class == SizeClass::Root {
                        return false;
                    }
                    if *v_idx < ei.vftypes.len() {
                        ei.vftypes[*v_idx]
                            .iter()
                            .filter_map(|&f| f)
                            .any(|ft| self.type_contains_grow_shrink(ft))
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub fn contains_grow_shrink(&mut self, t: TypeId) -> bool {
        match self.ast.types[t].kind {
            TypeKind::Array { akind, .. } => akind == ArrayKind::GrowShrink,
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                if self.class_of(t) == SizeClass::Root {
                    return false;
                }
                self.any_field(t, |tc, ft| tc.contains_grow_shrink(ft))
            }
            _ => false,
        }
    }

    pub fn resizable_array_in(&mut self, t: TypeId) -> Option<TypeId> {
        if self.class_of(t) != SizeClass::Resizable {
            return None;
        }
        if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
            return Some(t);
        }
        let mut arr = None;
        self.any_field(t, |tc, ft| {
            arr = tc.resizable_array_in(ft);
            arr.is_some()
        });
        arr
    }

    pub fn is_grow_shrink_root(&self, r: Option<VarDefId>) -> bool {
        let Some(id) = r else { return false };
        let vd = &self.ast.vardefs[id];
        if vd.grow_shrink {
            return true;
        }
        vd.ty.is_some_and(|t| self.type_contains_grow_shrink(t))
    }

    pub fn grow_shrink_elems(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        match self.ast.types[t].kind {
            TypeKind::Array { akind, sub, .. } => {
                if akind == ArrayKind::GrowShrink {
                    out.push(sub);
                } else {
                    self.grow_shrink_elems(sub, out);
                }
            }
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                self.each_field(t, |tc, ft| tc.grow_shrink_elems(ft, out));
            }
            _ => {}
        }
    }

    pub fn grow_shrink_contains(&mut self, t: TypeId, of: TypeId) -> bool {
        // Memoized when can_contain's would be: both types complete.
        let key = (t, of);
        if let Some(&ans) = self.gscontains.get(&key) {
            return ans;
        }
        let stable = self.typesbuilding == 0
            && self.stabletypes.ready(self.ast, Some(t))
            && self.stabletypes.ready(self.ast, Some(of));
        let mut elems = Vec::new();
        self.grow_shrink_elems(t, &mut elems);
        let res = elems.into_iter().any(|e| self.can_contain(e, of));
        if stable {
            self.gscontains.insert(key, res);
        }
        res
    }

    pub fn grow_shrink_can_hold(&mut self, r: VarDefId, of: Option<TypeId>) -> bool {
        if !self.is_grow_shrink_root(Some(r)) {
            return false;
        }
        let Some(of) = of else {
            return true;
        };
        if let Some(rt) = self.ast.vardefs[r].ty {
            return self.grow_shrink_contains(rt, of);
        }
        if self.ast.vardefs[r].gs_via || self.ast.vardefs[r].gs_elems.is_empty() {
            return true;
        }
        let gselems = self.ast.vardefs[r].gs_elems.clone();
        gselems.into_iter().any(|e| self.can_contain(e, of))
    }

    pub fn bound_reaches_grow_shrink(&mut self, r: VarDefId, of: TypeId, byteview: bool) -> bool {
        let mut reach = Vec::new();
        self.bound_reach(r, &mut reach);
        reach.into_iter().any(|t| {
            self.grow_shrink_contains(t, of)
                || (byteview && self.contains_grow_shrink(t) && self.viewable(t))
        })
    }

    pub fn into_grow_shrink(&mut self, v: &Prov, root: VarDefId, t: TypeId, holder: bool) -> bool {
        let mut pointees = Vec::new();
        if holder {
            self.ref_pointees(t, &mut pointees);
        } else {
            pointees.push(self.pointee_of(t));
        }
        let mut intogs =
            v.byte_view && self.is_grow_shrink_root(Some(root)) && self.may_be_viewed(root);
        for pt in pointees {
            intogs |= self.grow_shrink_can_hold(root, Some(pt));
        }
        intogs
    }

    pub fn grow_shrink_taint(
        &mut self,
        p: &Prov,
        t: TypeId,
        mut reach: Option<&mut bool>,
    ) -> Option<VarDefId> {
        if !is_ref_or_slice(&self.ast.types[t]) {
            return None;
        }
        for a in &p.roots.alts {
            if a.slotread {
                continue;
            }
            let Some(r) = a.root else { continue };
            if self.into_grow_shrink(p, r, t, false) {
                return Some(r);
            }
            if !a.exact {
                let pt = self.pointee_of(t);
                if self.bound_reaches_grow_shrink(r, pt, p.fresh_view) {
                    if let Some(reach_ref) = reach.as_deref_mut() {
                        *reach_ref = true;
                    }
                    return Some(r);
                }
            }
        }
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind
            && matches!(self.ast.types[sub].kind, TypeKind::Slice { .. })
        {
            let slot_view = self.slot_view(p, sub);
            return self.grow_shrink_taint(&slot_view, sub, reach);
        }
        None
    }

    pub fn stored_into_grow_shrink(
        &mut self,
        v: &Val,
        roots: &Roots,
        t: TypeId,
        holder: bool,
        reach: &mut bool,
    ) -> Option<VarDefId> {
        if holder {
            for a in &roots.alts {
                if !a.slotread
                    && let Some(r) = a.root
                    && self.into_grow_shrink(&v.prov, r, t, true)
                {
                    return Some(r);
                }
            }
            return None;
        }
        let mut p = v.prov.clone();
        p.roots.take_alts(roots);
        let r = self.grow_shrink_taint(&p, t, Some(reach))?;
        // Through a local view of what a parameter's slice views (which only
        // bounds it), the array is reached through the caller's storage.
        if !*reach && self.through_local_view_of_param(r) {
            *reach = true;
        }
        Some(r)
    }

    /// Whether the value stored is read through a local slice variable and
    /// `r` is what a parameter `p: E[:]&`'s slice views, not its slot.
    fn through_local_view_of_param(&mut self, r: VarDefId) -> bool {
        let Some(mut n) = self.fitnode else {
            return false;
        };
        while let NodeKind::Index { obj, .. }
        | NodeKind::Dot { obj, .. }
        | NodeKind::Unary { expr: obj, .. } = self.ast.nodes[n].kind
        {
            n = obj;
        }
        let Some(local) = self.ast.nodes[n].vdef else {
            return false;
        };
        let d = &self.ast.vardefs[local];
        if d.is_param
            || !d
                .ty
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Slice { .. }))
        {
            return false;
        }
        let Some(sp) = self.cur_real_frame().spec else {
            return false;
        };
        let np = self.ast.fnspecs[sp].params.len();
        (0..np).any(|i| {
            let p = self.ast.fnspecs[sp].params[i];
            // (A reference to the slice slot the caller names.)
            let slot = self.ast.vardefs[p].ty.is_some_and(|t| {
                matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. }
                    if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
            });
            slot && self.view_class_of(sp, i) == Some(r) && self.ref_root_of(p) != Some(r)
        })
    }

    /// Whether the value stored reaches a grow-shrink array through a
    /// variable rebound into it (§5.2): through a reference to that slice
    /// variable (true), or from a nested function capturing the variable
    /// (false); and that variable.
    pub fn rebind_store(&self) -> Option<(bool, VarDefId)> {
        let mut n = self.fitnode?;
        while let NodeKind::Unary { expr, .. } = self.ast.nodes[n].kind {
            n = expr;
        }
        // A nested function's store of a view of the variable, a subslice
        // included, is its call's (§5.2, §7.5).
        let mut whole = n;
        while let NodeKind::SliceExpr { obj, .. } | NodeKind::Unary { expr: obj, .. } =
            self.ast.nodes[whole].kind
        {
            whole = obj;
        }
        if let Some(v) = self.ast.nodes[whole].vdef
            && self.ast.vardefs[v].gs_rebind_at.is_some()
            && self.ast.vardefs[v].owner_spec != self.cur_real_frame().spec
        {
            return Some((false, v));
        }
        let v = self.ast.nodes[n].vdef?;
        let d = &self.ast.vardefs[v];
        if d.gs_rebind_at.is_some() {
            return (d.owner_spec != self.cur_real_frame().spec).then_some((false, v));
        }
        let slot_ref = d.ty.is_some_and(|t| {
            matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. }
                if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }))
        });
        let r = d.ref_prov.roots.alts.iter().find_map(|a| {
            a.root
                .filter(|&r| self.ast.vardefs[r].gs_rebind_at.is_some())
        })?;
        slot_ref.then_some((true, r))
    }

    pub fn never_stored_error(&self, root: VarDefId, may: bool, reach: bool) -> String {
        let stored = ": such a reference lives in a variable, is passed down or returned, and is never stored (§5.2)";
        if reach {
            return format!(
                "storing a reference that may point into a grow-shrink array {}{stored}",
                self.reached_through_str(root)
            );
        }
        let r_ty = self.ast.vardefs[root].ty;
        let r_name = &self.ast.vardefs[root].name;
        // Through a reference to what holds the array by value, the store
        // may point into that storage itself.
        // The storage behind a parameter has the parameter's pointee type.
        let behind = self.cur_real_frame().spec.and_then(|sp| {
            self.ast.fnspecs[sp]
                .params
                .iter()
                .copied()
                .find(|&p| self.ref_root_of(p) == Some(root))
                .and_then(|p| self.ast.vardefs[p].ty)
        });
        let holds_inline = r_ty
            .or(behind)
            .is_some_and(|t| match self.ast.types[t].kind {
                TypeKind::Ref { sub, .. } => self.holds_grow_shrink_inline(sub),
                _ => self.holds_grow_shrink_inline(t),
            });
        if may && !holds_inline && r_ty.is_none_or(|t| is_ref_or_slice(&self.ast.types[t])) {
            return format!(
                "storing a reference that may point into a grow-shrink array, as {r_name} may{stored}"
            );
        }
        let may_str = if may { "that may point " } else { "" };
        format!(
            "storing a reference {may_str}into {r_name}, which holds a grow-shrink array{stored}"
        )
    }

    pub fn reached_through_str(&self, root: VarDefId) -> String {
        let r_name = &self.ast.vardefs[root].name;
        if self.ast.vardefs[root].ty.is_some() {
            format!("reached through {r_name}'s references")
        } else {
            format!("reached through the caller's storage behind {r_name}")
        }
    }

    /// Whether values of `t` hold a grow-shrink array by value, not only
    /// through references.
    fn holds_grow_shrink_inline(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Array {
                akind: crate::token::ArrayKind::GrowShrink,
                ..
            } => true,
            TypeKind::Array { sub, .. } => self.holds_grow_shrink_inline(*sub),
            TypeKind::Struct { st, .. } => self.ast.structs[*st]
                .fields
                .iter()
                .filter_map(|f| f.ty)
                .any(|ft| self.holds_grow_shrink_inline(ft)),
            _ => false,
        }
    }
}
