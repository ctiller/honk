use crate::ast::types::is_optional;
use crate::ast::*;

use super::exprs_num::implicit_int;
use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_cond(&mut self, n: NodeId) -> Val {
        let prev_dst = std::mem::take(&mut self.curdst);
        let prev_inreturn = self.inreturn;
        self.inreturn = false;
        let mut v = self.check_v(n, None);
        self.inreturn = prev_inreturn;
        self.curdst = prev_dst;

        let narrowed_opt = if matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) {
            if let Some(vd) = self.ast.nodes[n].vdef {
                let is_opt = self.ast.vardefs[vd]
                    .ty
                    .is_some_and(|t| is_optional(&self.ast.types[t]));
                is_opt && self.ast.vardefs[vd].narrowed.is_some()
            } else {
                false
            }
        } else {
            false
        };

        if !narrowed_opt {
            v = self.decay_ref(&v);
        }
        self.ast.nodes[n].expr_type = v.ty;
        if let Some(vt) = v.ty
            && !narrowed_opt
            && !matches!(self.ast.types[vt].kind, TypeKind::PrimBool)
            && !is_optional(&self.ast.types[vt])
        {
            let t_str = self.type_str(vt);
            self.error(
                n,
                format!("condition must be bool or an optional, got {t_str}"),
            );
        }
        v
    }

    pub fn unify_branch(
        &mut self,
        a: Option<TypeId>,
        b: Option<TypeId>,
        at: NodeId,
        wantvalue: bool,
    ) -> Option<TypeId> {
        let (Some(a), Some(b)) = (a, b) else {
            return a.or(b);
        };
        if self.type_eq(a, b) {
            return Some(a);
        }
        if self.top_const_eq(a, b) {
            return Some(if self.ast.types[a].cq { a } else { b });
        }
        let (a_kind, b_kind) = (
            self.ast.types[a].kind.clone(),
            self.ast.types[b].kind.clone(),
        );
        if let (TypeKind::PrimInt(as_storage), TypeKind::PrimInt(bs_storage)) = (&a_kind, &b_kind) {
            let (a_ix, b_ix) = (self.ast.types[a].ix.clone(), self.ast.types[b].ix.clone());
            if a_ix.is_some() || b_ix.is_some() {
                if let (Some(a_ix_val), Some(b_ix_val)) = (&a_ix, &b_ix)
                    && a_ix_val.arr.is_some()
                    && a_ix_val.arr == b_ix_val.arr
                {
                    let upto = a_ix_val.upto || b_ix_val.upto;
                    let (arr, line) = (b_ix_val.arr.unwrap(), self.ast.nodes[at].line);
                    if implicit_int(*as_storage, *bs_storage) {
                        return Some(self.ast.index_type_of(*bs_storage, arr, upto, line));
                    }
                    if implicit_int(*bs_storage, *as_storage) {
                        return Some(self.ast.index_type_of(*as_storage, arr, upto, line));
                    }
                }
                return self.unify_branch(
                    Some(self.ast.no_index(a)),
                    Some(self.ast.no_index(b)),
                    at,
                    wantvalue,
                );
            }
            if implicit_int(*as_storage, *bs_storage) {
                return Some(b);
            }
            if implicit_int(*bs_storage, *as_storage) {
                return Some(a);
            }
        }
        if matches!(a_kind, TypeKind::PrimFloat { .. })
            && matches!(b_kind, TypeKind::PrimFloat { .. })
        {
            return Some(self.ast.flt_types[1]);
        }
        if matches!(a_kind, TypeKind::PrimInt(..)) && matches!(b_kind, TypeKind::PrimFloat { .. }) {
            return Some(b);
        }
        if matches!(a_kind, TypeKind::PrimFloat { .. }) && matches!(b_kind, TypeKind::PrimInt(..)) {
            return Some(a);
        }
        if !wantvalue {
            return Some(self.ast.void_type);
        }
        let (a_str, b_str) = (self.type_str(a), self.type_str(b));
        self.error(
            at,
            format!("branches have mismatched types: {a_str} vs {b_str}"),
        );
    }

    pub fn void_val(&self) -> Val {
        Val {
            ty: Some(self.ast.void_type),
            ..Default::default()
        }
    }

    pub fn check_ref_of(&mut self, x: NodeId) -> Val {
        let child = match self.ast.nodes[x].kind {
            NodeKind::Unary { expr, .. } => expr,
            _ => unreachable!(),
        };
        let prev_dst = std::mem::take(&mut self.curdst);
        let lv = self.check_lvalue(child);
        self.curdst = prev_dst;
        if let Some(vd) = lv.var {
            self.require_assigned(vd, x);
        }
        let lv_ty = lv.ty.unwrap();
        if lv.var.is_none()
            && !lv.fotail
            && !matches!(self.ast.types[lv_ty].kind, TypeKind::Ref { .. })
            && self.class_of(lv_ty) == SizeClass::Resizable
        {
            self.no_resizable_ref(x);
        }
        if matches!(self.ast.types[lv_ty].kind, TypeKind::Ref { .. }) {
            if lv.var.is_none() {
                return self.container_read(lv);
            }
            return Val {
                ty: Some(self.load_type(lv_ty)),
                prov: self.ref_prov_of(lv.var.unwrap()),
                ..Default::default()
            };
        }
        let line = self.ast.nodes[x].line;
        let plain = self.ast.plain_of(lv_ty);
        let ref_ty = self.ast.ref_to(plain, line, false);
        let mut v = Val {
            ty: Some(ref_ty),
            prov: lv.prov.clone(),
            ..Default::default()
        };
        let is_slice = matches!(self.ast.types[lv_ty].kind, TypeKind::Slice { .. });
        // An implicit `&` made for a read-only destination stays read-only.
        // So is `&K` of a `let` global, a named constant (§11.1, §9.5).
        let made_const = self.read_refs.contains(&x)
            || lv.var.is_some_and(|vd| {
                let d = &self.ast.vardefs[vd];
                (d.is_global && !d.is_var) || self.adaptable_let(vd)
            });
        let mut writable = lv.prov.writable
            && !lv.isvarint
            && !made_const
            && (is_slice || !self.ast.types[lv_ty].cq);
        if let Some(vd) = lv.var
            && is_slice
        {
            writable = writable && self.ref_prov_of(vd).writable;
        }
        v.prov.writable = writable;
        if let Some(t) = v.ty {
            self.ast.types[t].cq = !writable;
        }
        if let Some(vd) = lv.var
            && writable
        {
            self.note_writable_ref(vd, x);
        }
        if let Some(sv) = self.slice_var_of(lv.var) {
            self.ast.vardefs[sv].slot_ref = true;
        }
        v
    }

    /// A local `let` of an adaptable float expression (flow_decl:
    /// `const_lit`) that no use has adapted yet: "A writable reference to
    /// such a `let` is a compile error" (§6.3), so a reference to it is
    /// read-only, as one to a `const` variable is (§9.6). Once a use has
    /// adapted it, binding a reference at all is the error
    /// note_writable_ref reports.
    pub fn adaptable_let(&self, d: VarDefId) -> bool {
        let vd = &self.ast.vardefs[d];
        vd.const_lit
            && vd.const_use.is_none()
            && vd
                .ty
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::PrimFloat { .. }))
    }

    pub fn note_writable_ref(&mut self, d: VarDefId, at: NodeId) {
        if self.ast.vardefs[d].ref_write.is_none() {
            self.ast.vardefs[d].ref_write = Some(at);
        }
        let (
            name,
            nonneg_use,
            mark_use,
            const_use,
            const_what,
            extent_use,
            extent_what,
            extent_cap,
        ) = {
            let vd = &self.ast.vardefs[d];
            (
                vd.name.clone(),
                vd.nonneg_use,
                vd.mark_use,
                vd.const_use,
                vd.const_what.clone(),
                vd.extent_use,
                vd.extent_what.clone(),
                vd.extent_cap,
            )
        };
        if let Some(nu) = nonneg_use {
            // Reported at the later of the two places (§6.1).
            if src_before(self.ast.nodes[at].line, self.ast.nodes[nu].line) {
                let what = self.ast.vardefs[d].nonneg_what.clone();
                let at_line = self.where_line(self.ast.nodes[at].line);
                self.error(nu, format!("{what}, but a writable reference bound to {name} at {at_line} may make it negative (§4.4, §6.1); convert it with `as`"));
            } else {
                let msg = nonneg_binding_msg(&name, &self.where_line(self.ast.nodes[nu].line));
                self.error(self.bound_name(at), msg);
            }
        }
        if let Some(mu) = mark_use {
            // The resize is then no shrink back: through a parameter, it
            // needs excl (§9.6).
            if let Some(call) = self.ast.vardefs[d].mark_call
                && let NodeKind::Call { args, callee, .. } = &self.ast.nodes[call].kind
            {
                let recv = match &self.ast.nodes[*callee].kind {
                    NodeKind::Dot { obj, .. } => Some(*obj),
                    _ => args.first().copied(),
                };
                if let Some(r) = recv {
                    self.check_shrink_right(call, r);
                }
            }
            let mu_line = self.where_line(self.ast.nodes[mu].line);
            self.error(at, format!("{name} is bound to a writable reference here, through which it may change, while the resize at {mu_line} relies on it still holding the length it was bound to (§4.4, §5.2); bind the reference to a copy of it, or make {name} a var"));
        }
        if let Some(cu) = const_use {
            let cu_line = self.where_line(self.ast.nodes[cu].line);
            self.error(at, format!("{name} is bound to a writable reference here, through which it may change, while the {const_what} at {cu_line} relies on it keeping its initializer's value, as a named constant (§4.4, §11.1); bind the reference to a copy of it, or declare {name} const"));
        }
        if let Some(eu) = extent_use
            && !self.type_fixes_extent(d, extent_cap)
        {
            let what = if extent_cap { "capacity" } else { "length" };
            let eu_line = self.where_line(self.ast.nodes[eu].line);
            self.error(at, format!("{name} is bound to a writable reference here, through which its {what} may change, while the {extent_what} at {eu_line} relies on it keeping its initializer's (§3.3, §4.4, §11.1); bind the reference to a copy of it, or give {name} a type that fixes its {what}"));
        }
    }

    /// Where a reference is bound to a variable: the variable `&v` names.
    pub fn bound_name(&self, n: NodeId) -> NodeId {
        match self.ast.nodes[n].kind {
            NodeKind::Unary {
                op: crate::token::TType::BitAnd,
                expr,
            } => expr,
            _ => n,
        }
    }

    /// `cmp` words the comparison, as "comparing u64 with i64".
    pub fn rely_on_nonneg(&mut self, v: &Val, at: NodeId, cmp: &str) -> Option<VarDefId> {
        let mut cur = v.nonnegfrom;
        while let Some(d) = cur {
            if self.ast.vardefs[d].ref_write.is_some() {
                return Some(d);
            }
            if self.ast.vardefs[d].nonneg_use.is_none() {
                let via = v.nonnegfrom.unwrap_or(d);
                let via_name = &self.ast.vardefs[via].name;
                let rest = if via != d {
                    format!(", which rests on {}", self.ast.vardefs[d].name)
                } else {
                    String::new()
                };
                let what = format!("{cmp} relies on {via_name} being non-negative{rest}");
                self.ast.vardefs[d].nonneg_use = Some(at);
                self.ast.vardefs[d].nonneg_what = what;
            }
            cur = self.ast.vardefs[d].nonneg_from;
        }
        None
    }

    pub fn rely_on_constant(&mut self, use_ctx: &mut ConstUse, d: VarDefId) {
        if let Some(rw) = self.ast.vardefs[d].ref_write {
            let named_name = use_ctx
                .named
                .map(|n| self.ast.vardefs[n].name.clone())
                .unwrap_or_default();
            let d_name = self.ast.vardefs[d].name.clone();
            let rests = if Some(d) != use_ctx.named {
                format!(", which rests on {d_name}'s")
            } else {
                String::new()
            };
            let rw_line = self.where_line(self.ast.nodes[rw].line);
            let uwhat = use_ctx.what;
            self.error(use_ctx.at, format!("the {uwhat} relies on {named_name} keeping its initializer's value{rests}, but a writable reference bound to {d_name} at {rw_line} may change it (§4.4, §11.1); bind that reference to a copy of it, or declare {d_name} const"));
        }
        if self.ast.vardefs[d].const_use.is_none() {
            self.ast.vardefs[d].const_use = Some(use_ctx.at);
            self.ast.vardefs[d].const_what = use_ctx.what.to_string();
        }
    }

    pub fn rely_on_named(&mut self, v: &Val, at: NodeId) {
        if self.unifytrial || v.constfrom.is_none() {
            return;
        }
        let mut use_ctx = ConstUse {
            at,
            what: "use as a literal",
            named: v.constfrom,
        };
        let mut cur = v.constfrom;
        while let Some(d) = cur {
            self.rely_on_constant(&mut use_ctx, d);
            cur = self.ast.vardefs[d].const_from;
        }
    }

    pub fn type_fixes_extent(&mut self, d: VarDefId, cap: bool) -> bool {
        let Some(t) = self.ast.vardefs[d].ty else {
            return false;
        };
        if let TypeKind::Array {
            akind, size_expr, ..
        } = &self.ast.types[t].kind
        {
            if cap {
                *akind == ArrayKind::Limited && size_expr.is_some()
            } else {
                *akind == ArrayKind::Fixed
            }
        } else {
            false
        }
    }

    pub fn rely_on_extent(&mut self, use_ctx: Option<&mut ConstUse>, d: VarDefId, cap: bool) {
        let Some(use_ctx) = use_ctx else {
            return;
        };
        if self.type_fixes_extent(d, cap) {
            return;
        }
        let what = if cap { "capacity" } else { "length" };
        let named_name = use_ctx
            .named
            .map(|n| self.ast.vardefs[n].name.clone())
            .unwrap_or_default();
        let d_name = self.ast.vardefs[d].name.clone();
        let rests = if Some(d) != use_ctx.named {
            format!(", which rests on {d_name}'s")
        } else {
            String::new()
        };
        if self.ast.vardefs[d].ty.is_some() && self.ast.vardefs[d].is_var {
            let t_str = self.type_str(self.ast.vardefs[d].ty.unwrap());
            let uwhat = use_ctx.what;
            self.error(use_ctx.at, format!("the {uwhat} relies on {named_name} keeping its initializer's {what}{rests}, but {d_name} is a var of type {t_str}, which does not fix it (§3.3); declare {d_name} let, or give it a type that fixes its {what}"));
        }
        if let Some(rw) = self.ast.vardefs[d].ref_write {
            let rw_line = self.where_line(self.ast.nodes[rw].line);
            let uwhat = use_ctx.what;
            self.error(use_ctx.at, format!("the {uwhat} relies on {named_name} keeping its initializer's {what}{rests}, but a writable reference bound to {d_name} at {rw_line} may change it (§3.3, §4.4, §11.1); bind that reference to a copy of it, or give {d_name} a type that fixes its {what}"));
        }
        if self.ast.vardefs[d].extent_use.is_none() {
            self.ast.vardefs[d].extent_use = Some(use_ctx.at);
            self.ast.vardefs[d].extent_what = use_ctx.what.to_string();
            self.ast.vardefs[d].extent_cap = cap;
        }
    }

    pub fn check_var_extent(&mut self, d: VarDefId, at: NodeId) {
        let (is_var, extent_use, extent_cap, extent_what, ty, name) = {
            let vd = &self.ast.vardefs[d];
            (
                vd.is_var,
                vd.extent_use,
                vd.extent_cap,
                vd.extent_what.clone(),
                vd.ty,
                vd.name.clone(),
            )
        };
        if !is_var || extent_use.is_none() || self.type_fixes_extent(d, extent_cap) {
            return;
        }
        let what = if extent_cap { "capacity" } else { "length" };
        let eu_node = extent_use.unwrap();
        let eu_line = self.where_line(self.ast.nodes[eu_node].line);
        let t_str = ty.map(|t| self.type_str(t)).unwrap_or_default();
        self.error(at, format!("{name} is a var of type {t_str}, which does not fix its {what}, while the {extent_what} at {eu_line} relies on it keeping its initializer's (§3.3); declare {name} let, or give it a type that fixes its {what}"));
    }
}

/// Whether `a` comes before `b` in the source.
pub fn src_before(a: crate::diag::Line, b: crate::diag::Line) -> bool {
    (a.file_idx, a.line, a.col) < (b.file_idx, b.line, b.col)
}

/// A u64 comparison's error at the binding of a writable reference to the
/// `let` it relies on, the comparison being at `cmp_line` (§6.1).
pub fn nonneg_binding_msg(name: &str, cmp_line: &str) -> String {
    format!(
        "{name} is bound to a writable reference here, through which it may become negative, while the comparison with a u64 at {cmp_line} relies on its value being non-negative (§4.4, §6.1); convert the signed side with `as` there"
    )
}
