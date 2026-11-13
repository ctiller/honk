use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn decay_ref(&mut self, v: &Val) -> Val {
        let vt = v.ty.expect("a checked value has a type");
        if !is_plain_ref(&self.ast.types[vt]) {
            return v.clone();
        }
        let sub = match self.ast.types[vt].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => unreachable!(),
        };
        let mut r = Val::default();
        let loaded = self.load_type(sub);
        r.ty = Some(loaded);
        r.pointee = true;
        if matches!(self.ast.types[loaded].kind, TypeKind::Slice { .. }) {
            let sv = self.slot_view(&v.prov, loaded);
            r.prov = sv.clone();
            r.prov.writable = sv.writable;
            r.prov.byte_view = sv.byte_view;
            r.prov.fresh_view = sv.fresh_view;
            r.slot = v.prov.clone();
            r.hasslot = true;
        } else {
            r.prov = v.prov.clone();
            r.prov.roots.clear_reads();
            r.prov.writable = v.prov.writable && !is_varint_t(&self.ast.types[sub]);
            r.prov.byte_view = v.prov.byte_view && self.holds_plain_ref(loaded);
            if self.holds_plain_ref(loaded) {
                r.contents = self.held_at(&r.prov.roots, false);
                r.holderset = true;
                r.holderfrom = self.holder_source(&r.prov.roots);
                self.mark_class_copy(&mut r);
            }
        }
        r.isvarint = is_varint_t(&self.ast.types[sub]);
        r
    }

    pub fn keeps_ref(&mut self, v: &Val, dt: Option<TypeId>) -> bool {
        let vt = v.ty.expect("a checked value has a type");
        if !is_plain_ref(&self.ast.types[vt]) {
            return true;
        }
        let dt = dt.expect("every caller passes the destination type");
        if matches!(self.ast.types[dt].kind, TypeKind::Ref { .. }) {
            return true;
        }
        if matches!(self.ast.types[dt].kind, TypeKind::Slice { .. })
            && let TypeKind::Ref { sub, .. } = self.ast.types[vt].kind
            && matches!(self.ast.types[sub].kind, TypeKind::Array { .. })
        {
            return true;
        }
        false
    }

    pub fn auto_ref(&mut self, n: NodeId, v: &mut Val, writes: bool) -> NodeId {
        if !self.referenceable(n, v) {
            self.no_resizable_ref(n);
        }
        if let NodeKind::Ident { .. } = self.ast.nodes[n].kind
            && let Some(vd) = self.ast.nodes[n].vdef
        {
            if self.adaptable_let(vd) {
                v.prov.writable = false;
            }
            if writes && v.prov.writable {
                self.note_writable_ref(vd, n);
            }
        }
        let line = self.ast.nodes[n].line;
        let u = self.ast.new_node(
            NodeKind::Unary {
                op: TType::BitAnd,
                expr: n,
            },
            line,
        );
        self.ast.nodes[u].synth = true;
        self.slot_roots(v);
        let plain = self.ast.plain_of(self.storage_type(v).unwrap());
        let rty = self.ast.ref_to(plain, line, false);
        self.ast.types[rty].cq = !v.prov.writable;
        if !writes {
            self.read_refs.insert(u);
        }
        v.ty = Some(rty);
        v.lvalue = false;
        self.ast.nodes[u].expr_type = Some(rty);
        u
    }

    pub fn slot_roots(&mut self, v: &mut Val) {
        if !v.hasslot
            || v.ty
                .is_none_or(|t| !matches!(self.ast.types[t].kind, TypeKind::Slice { .. }))
        {
            return;
        }
        v.held = v.prov.clone();
        v.hasheld = true;
        v.prov.roots.take_alts(&v.slot.roots);
        v.prov.writable = v.slot.writable;
        v.hasslot = false;
        for a in &v.prov.roots.alts {
            if let Some(sv) = self.slice_var_of(a.root) {
                self.ast.vardefs[sv].slot_ref = true;
            }
        }
    }

    pub fn storage_type(&self, v: &Val) -> Option<TypeId> {
        if (v.lvalue || v.storagebranches) && v.isvarint {
            Some(self.ast.int_types[IntStorage::Varint as usize])
        } else {
            v.ty
        }
    }

    pub fn binds_ref(&mut self, v: &Val, dt: Option<TypeId>) -> bool {
        let dt = dt.expect("every caller passes the destination type");
        if matches!(self.ast.types[dt].kind, TypeKind::Ref { .. })
            && v.lvalue
            && v.ty
                .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            && !v.isnull
            && let TypeKind::Ref { sub, .. } = self.ast.types[dt].kind
            && let Some(st) = self.storage_type(v)
        {
            return self.type_eq(st, sub);
        }
        false
    }

    /// Whether temporary `v` binds const reference destination `dt`: a
    /// reference into a temporary may be passed down to a callee, read-only
    /// (§9.2, §9.5).
    pub fn temp_binds_const_ref(&mut self, v: &Val, dt: TypeId) -> bool {
        let TypeKind::Ref {
            sub,
            len_storage: None,
            ..
        } = self.ast.types[dt].kind
        else {
            return false;
        };
        if v.lvalue || v.storagebranches || v.isnull || v.emptyarr || v.hasslot {
            return false;
        }
        let Some(t) = v.ty else { return false };
        if t == self.fntype
            || is_ref_or_slice(&self.ast.types[t])
            || self.has_generics(sub)
            || !(self.ast.types[dt].cq || self.ast.types[sub].cq)
        {
            return false;
        }
        self.top_const_eq(t, sub)
    }

    pub fn is_non_fixed_lvalue(&mut self, v: &Val) -> bool {
        v.lvalue
            && v.ty.is_some_and(|t| {
                !is_ref_or_slice(&self.ast.types[t]) && self.class_of(t) != SizeClass::Fixed
            })
    }

    pub fn is_non_fixed_ref(&mut self, v: &Val) -> bool {
        let vt = v.ty.expect("a checked value has a type");
        if is_plain_ref(&self.ast.types[vt])
            && let TypeKind::Ref { sub, .. } = self.ast.types[vt].kind
        {
            let loaded = self.load_type(sub);
            return self.class_of(loaded) != SizeClass::Fixed;
        }
        false
    }

    pub fn referenceable(&mut self, n: NodeId, v: &Val) -> bool {
        if v.ty
            .is_some_and(|t| self.class_of(t) != SizeClass::Resizable)
        {
            return true;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) {
            return true;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::Dot { .. }) {
            return self.fields_in_frame(n);
        }
        false
    }

    pub fn fields_in_frame(&mut self, d: NodeId) -> bool {
        let obj = match self.ast.nodes[d].kind {
            NodeKind::Dot { obj, .. } => obj,
            _ => return false,
        };
        let ot_opt = self.ast.nodes[obj].expr_type;
        let mut ot = ot_opt.expect("a checked field access's object has a type");
        let pointee = matches!(self.ast.types[ot].kind, TypeKind::Ref { .. });
        if pointee {
            ot = match self.ast.types[ot].kind {
                TypeKind::Ref { sub, .. } => sub,
                _ => unreachable!(),
            };
        }
        if !matches!(self.ast.types[ot].kind, TypeKind::Struct { .. }) {
            return false;
        }
        let st_id = match self.ast.types[ot].kind {
            TypeKind::Struct { st, .. } => st,
            _ => unreachable!(),
        };
        if self.ast.structs[st_id].is_root {
            return true;
        }
        let inst_id = self.get_struct_inst(ot);
        if !self.ast.structinsts[inst_id].frame_obj {
            return false;
        }
        let is_od = matches!(self.ast.nodes[obj].kind, NodeKind::Dot { .. });
        pointee || !is_od || self.fields_in_frame(obj)
    }

    pub fn no_resizable_ref(&mut self, at: NodeId) -> ! {
        self.error(at, "cannot reference a resizable value nested in a variable-size prefix or an ADT payload; reference the owning variable instead")
    }

    pub fn user_ref_of(&self, n: NodeId) -> bool {
        if let NodeKind::Unary {
            op: TType::BitAnd, ..
        } = self.ast.nodes[n].kind
        {
            !self.ast.nodes[n].synth
        } else {
            false
        }
    }

    pub fn implicit_copy(&mut self, v: &Val, n: NodeId, dt: TypeId) -> bool {
        if !self.reachable {
            return false;
        }
        if is_ref_or_slice(&self.ast.types[dt]) || matches!(self.ast.types[dt].kind, TypeKind::Void)
        {
            return false;
        }
        if self.class_of(dt) == SizeClass::Fixed {
            return false;
        }
        let vt = v.ty.expect("a checked value has a type");
        let src = if is_plain_ref(&self.ast.types[vt]) {
            match self.ast.types[vt].kind {
                TypeKind::Ref { sub, .. } => sub,
                _ => vt,
            }
        } else {
            vt
        };
        if self.class_of(src) == SizeClass::Fixed || is_varint_t(&self.ast.types[src]) {
            return false;
        }
        if !v.lvalue && !is_plain_ref(&self.ast.types[vt]) {
            return false;
        }
        if self.inreturn && v.lvalue && self.is_returned_local(n) {
            return false;
        }
        true
    }

    pub fn implicit_copy_error(&mut self, n: NodeId) -> ! {
        let expr_node = if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            expr
        } else {
            n
        };
        let what = self.expr_str(expr_node);
        self.error(n, format!("{what} is not fixed-size and is not copied implicitly (§4.1): pass copy({what}) for a copy, or bind it by reference"))
    }

    pub fn ref_copy_warning(&mut self, n: NodeId) {
        let child = match self.ast.nodes[n].kind {
            NodeKind::Unary { expr, .. } => expr,
            _ => n,
        };
        let what = self.expr_str(child);
        self.warn(n, format!("redundant &: the construct's value is a copy of {what} either way (§4.1); a reference-typed binding binds {what} without it"))
    }

    pub(super) fn owns_value_source(&self, n: NodeId) -> bool {
        match self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => {
                let Some(vd) = self.ast.nodes[n].vdef else {
                    return false;
                };
                self.is_own_local(n)
                    && self.ast.vardefs[vd]
                        .ty
                        .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            }
            NodeKind::Dot { obj, .. } => {
                self.ast.nodes[obj]
                    .expr_type
                    .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
                    && self.owns_value_source(obj)
            }
            _ => false,
        }
    }

    pub fn check_branch_copy(&mut self, v: &Val, n: NodeId, dt: Option<TypeId>, out: &mut Val) {
        out.storagebranches = v.storagebranches
            || (v.lvalue && self.referenceable(n, v))
            || v.ty.is_some_and(|t| is_plain_ref(&self.ast.types[t]));
        out.implicitcopy = v.implicitcopy;
        out.refcopies = v.refcopies.clone();
        let dt = dt.expect("every caller passes the destination type");
        if super::resources::is_linear(self.ast, dt) && self.owns_value_source(n) {
            return;
        }
        if !self.implicit_copy(v, n, dt) {
            return;
        }
        if self.argpath != Some(n) && self.joinpath != Some(n) {
            self.implicit_copy_error(n);
        }
        if out.implicitcopy.is_none() {
            out.implicitcopy = Some(n);
        }
    }
}
