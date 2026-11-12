//! The `excl` right a shrink needs (language §9.6): `pop`, `pop_n`,
//! `clear`, `resize(n)`, "and whole assignment of a value holding one" (a
//! resizable array), through a reference.

use super::state::TypeCheck;
use crate::ast::*;
use crate::token::ArrayKind;

impl TypeCheck<'_> {
    /// A shrink through a reference needs it declared `excl` (§9.6, §9.7):
    /// `xs.pop()` for a parameter or reference variable `xs: T[>..]&`.
    pub fn check_shrink_right(&mut self, c: NodeId, recv: NodeId) {
        self.shrink_right(Err(c), recv, "shrinking");
    }

    /// Lending `recv` on with `excl`, reported at `at`, needs the right too.
    pub fn check_shrink_right_at(&mut self, at: crate::diag::Line, recv: NodeId) {
        self.shrink_right(Ok(at), recv, "lending");
    }

    /// Whether values of `t` (or, for a reference, of what it refers to)
    /// hold a resizable (not limited) array by value, so that assigning one
    /// whole releases its elements.
    pub fn holds_resizable_inline(&self, t: TypeId) -> bool {
        let t = match self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => t,
        };
        self.holds_resizable(t, &mut Vec::new())
    }

    fn holds_resizable(&self, t: TypeId, seen: &mut Vec<usize>) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Array {
                akind: ArrayKind::Grow | ArrayKind::GrowShrink,
                ..
            } => true,
            TypeKind::Array { sub, .. } => self.holds_resizable(*sub, seen),
            TypeKind::Struct { st, .. } if !seen.contains(st) => {
                seen.push(*st);
                self.ast.structs[*st]
                    .fields
                    .iter()
                    .filter_map(|f| f.ty)
                    .any(|ft| self.holds_resizable(ft, seen))
            }
            _ => false,
        }
    }

    /// Whether a borrow of type `t` (a reference without `excl`, or any
    /// slice) grants less than `excl`.
    fn below_excl(&self, t: Option<TypeId>) -> bool {
        t.is_some_and(|t| match self.ast.types[t].kind {
            TypeKind::Ref { .. } => !self.ast.types[t].excl,
            TypeKind::Slice { .. } => true,
            _ => false,
        })
    }

    fn shrink_right(&mut self, at: Result<crate::diag::Line, NodeId>, recv: NodeId, verb: &str) {
        let recv = self.lent(recv);
        let name = match &self.ast.nodes[recv].kind {
            // A path reached through a borrow without excl: that borrow
            // grants at most append, whatever the field's right (§9.6,
            // §9.7). A call's reference result is such a borrow.
            NodeKind::Dot { .. } | NodeKind::Index { .. } => {
                let mut b = recv;
                // A reference field on the way (`h.r` in `h.r.a`, or `h.r`
                // itself) is such a borrow too.
                let mut via_field = false;
                while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } =
                    self.ast.nodes[b].kind
                {
                    via_field |= self.ast.nodes[b].field_idx >= 0
                        && self.below_excl(self.ast.nodes[b].expr_type);
                    b = obj;
                }
                let through = via_field
                    || match &self.ast.nodes[b].kind {
                        NodeKind::Call { .. } => self.below_excl(self.ast.nodes[b].expr_type),
                        _ => self.ast.nodes[b].vdef.is_some_and(|v| {
                            let d = &self.ast.vardefs[v];
                            d.is_param && self.below_excl(d.ty)
                        }),
                    };
                if !through {
                    return;
                }
                self.expr_str(recv)
            }
            NodeKind::Ident { name, .. } => {
                let Some(vd) = self.ast.nodes[recv].vdef else {
                    return;
                };
                // A reference variable takes its initializer's right (§9.7):
                // its written type's, or that of the reference variable it is
                // bound to.
                let mut vd = vd;
                for hop in 0.. {
                    if self.ast.vardefs[vd].is_param || self.written_ref_local(vd) {
                        break;
                    }
                    match self.bound_to_ref_var(vd) {
                        Some(src) if hop < 64 => vd = src,
                        _ if self.unmarked_owner_borrow(vd) => {
                            return self.report_shrink(at, name.clone(), verb);
                        }
                        _ => return,
                    }
                }
                let Some(t) = self.ast.vardefs[vd].ty else {
                    return;
                };
                if !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) || self.ast.types[t].excl
                {
                    return;
                }
                name.clone()
            }
            _ => return,
        };
        self.report_shrink(at, name, verb);
    }

    fn report_shrink(&mut self, at: Result<crate::diag::Line, NodeId>, name: String, verb: &str) {
        let msg = if verb == "lending" {
            format!("lending {name} exclusively needs the excl right (§9.6)")
        } else {
            format!("shrinking {name} needs the excl right (§9.6)")
        };
        match at {
            Ok(l) => self.error_line(l, msg),
            Err(c) => self.error(c, msg),
        }
    }
}
