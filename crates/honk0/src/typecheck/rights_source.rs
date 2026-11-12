//! Where a local reference's right comes from (language §9.7): "An
//! unannotated variable takes the right of its initializer", and an
//! annotated one the right its type declares.

use super::state::TypeCheck;
use crate::ast::*;

impl TypeCheck<'_> {
    /// The earlier reference variable or parameter an unannotated local is
    /// bound to (`var r .= a;`), whose right it takes (§9.7).
    pub(super) fn bound_to_ref_var(&self, vd: VarDefId) -> Option<VarDefId> {
        let d = &self.ast.vardefs[vd];
        // Each specialization has its own copy of the declaration; the one
        // checked here names this specialization's variables.
        self.ast.nodes.iter().find_map(|n| {
            let NodeKind::VarDecl {
                names,
                ty: None,
                inits,
                ..
            } = &n.kind
            else {
                return None;
            };
            if !names.contains(&d.name) || n.line != d.line {
                return None;
            }
            let src = self.ast.nodes[self.lent(*inits.first()?)].vdef?;
            let s = &self.ast.vardefs[src];
            (src != vd
                && s.owner_spec == d.owner_spec
                && s.ty
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. })))
            .then_some(src)
        })
    }

    /// Whether local reference `vd` holds less than excl where honk0 can
    /// tell: its type is written, or its initializer is a call, which
    /// grants excl only if its result is declared so (§9.6).
    pub(super) fn written_ref_local(&self, vd: VarDefId) -> bool {
        let d = &self.ast.vardefs[vd];
        self.ast.nodes.iter().any(|n| {
            let NodeKind::VarDecl {
                names, ty, inits, ..
            } = &n.kind
            else {
                return false;
            };
            if !names.contains(&d.name)
                || n.line.file_idx != d.line.file_idx
                || n.line.line != d.line.line
            {
                return false;
            }
            ty.is_some()
                || inits.first().is_some_and(|&i| {
                    // A call's result, or a reference stored in an element or
                    // field: it grants what its type declares.
                    let stored = match self.ast.nodes[i].kind {
                        NodeKind::Call { .. } => true,
                        NodeKind::Index { .. } | NodeKind::Dot { .. } => {
                            self.ast.nodes[i].expr_type.is_some_and(|t| {
                                matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                            })
                        }
                        _ => false,
                    };
                    stored
                        && self.ast.nodes[i].excl_at.is_none()
                        && !self.ast.nodes[i]
                            .expr_type
                            .is_some_and(|t| self.ast.types[t].excl)
                })
        })
    }

    /// Whether unannotated local `vd` borrows a variable that owns its
    /// storage (`var r .= xs;`, `let r = &xs;`) without `excl`, which grants
    /// append (or read) only (§9.6).
    pub(super) fn unmarked_owner_borrow(&self, vd: VarDefId) -> bool {
        let d = &self.ast.vardefs[vd];
        self.ast.nodes.iter().any(|n| {
            let NodeKind::VarDecl {
                names,
                ty: None,
                inits,
                ..
            } = &n.kind
            else {
                return false;
            };
            if !names.contains(&d.name) || n.line != d.line {
                return false;
            }
            let Some(&i) = inits.first() else {
                return false;
            };
            let src = self.lent(i);
            let owner = self.ast.nodes[src].vdef.is_some_and(|s| {
                let s = &self.ast.vardefs[s];
                s.owner_spec == d.owner_spec
                    && !s.is_param
                    && s.ty
                        .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            });
            owner && self.ast.nodes[i].excl_at.is_none() && self.ast.nodes[src].excl_at.is_none()
        })
    }
}
