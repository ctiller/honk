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
        let mut elems = Vec::new();
        self.grow_shrink_elems(t, &mut elems);
        elems.into_iter().any(|e| self.can_contain(e, of))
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
        self.grow_shrink_taint(&p, t, Some(reach))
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
        if may && r_ty.is_none_or(|t| is_ref_or_slice(&self.ast.types[t])) {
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
}
