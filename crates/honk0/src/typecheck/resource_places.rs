//! Typed reference-slot identities, independent of accumulated store history.

use crate::ast::*;

pub(super) fn place(ast: &Ast, n: NodeId) -> Option<FieldPath> {
    match ast.nodes[n].kind {
        NodeKind::Ident { .. } => Some((ast.nodes[n].vdef?, Vec::new())),
        NodeKind::Unary {
            op: crate::token::TType::BitAnd,
            expr,
        } => place(ast, expr),
        NodeKind::Dot { obj, .. } if ast.nodes[n].field_idx >= 0 => {
            let (v, mut path) = place(ast, obj)?;
            path.push(ast.nodes[n].field_idx as usize);
            Some((v, path))
        }
        NodeKind::Index { obj, idx } => {
            let NodeKind::IntLit { val, .. } = ast.nodes[idx].kind else {
                return place(ast, obj);
            };
            let (v, mut path) = place(ast, obj)?;
            path.push(usize::try_from(val).ok()?);
            Some((v, path))
        }
        _ => None,
    }
}

pub(super) fn overlaps(a: &FieldPath, b: &FieldPath) -> bool {
    a.0 == b.0 && (a.1.starts_with(&b.1) || b.1.starts_with(&a.1))
}
