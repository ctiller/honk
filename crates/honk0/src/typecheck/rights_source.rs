//! Where a local reference's right comes from (language §9.7): "An
//! unannotated variable takes the right of its initializer", and an
//! annotated one the right its type declares.

use super::state::TypeCheck;
use crate::ast::*;

impl TypeCheck<'_> {
    /// The `VarDecl` nodes at `l`'s file and line, in node order: the nodes
    /// scanned for one, without walking every node of the program.
    fn vardecls_at(&self, l: crate::diag::Line) -> Vec<NodeId> {
        let mut ix = self.vardecl_lines.borrow_mut();
        let n = self.ast.nodes.len();
        if ix.upto > n {
            ix.upto = 0;
            ix.at.clear();
        }
        for id in ix.upto..n {
            if matches!(self.ast.nodes[id].kind, NodeKind::VarDecl { .. }) {
                let nl = self.ast.nodes[id].line;
                ix.at.entry((nl.file_idx, nl.line)).or_default().push(id);
            }
        }
        ix.upto = n;
        ix.at
            .get(&(l.file_idx, l.line))
            .cloned()
            .unwrap_or_default()
    }

    /// The earlier reference variable or parameter an unannotated local is
    /// bound to (`var r .= a;`), whose right it takes (§9.7).
    pub(super) fn bound_to_ref_var(&self, vd: VarDefId) -> Option<VarDefId> {
        let d = &self.ast.vardefs[vd];
        // Each specialization has its own copy of the declaration; the one
        // checked here names this specialization's variables.
        self.vardecls_at(d.line).into_iter().find_map(|id| {
            let n = &self.ast.nodes[id];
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
        self.vardecls_at(d.line).into_iter().any(|id| {
            let n = &self.ast.nodes[id];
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
        self.vardecls_at(d.line).into_iter().any(|id| {
            let n = &self.ast.nodes[id];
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
