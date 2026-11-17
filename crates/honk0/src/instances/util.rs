//! Helpers for instance specialization: paths, storage, and literal
//! shapes.

use std::collections::HashMap;

use super::spec::storage;
use crate::ast::*;
use crate::clone::children;

pub(super) fn qual(ns: &str) -> String {
    if ns.is_empty() {
        String::new()
    } else {
        format!("{ns}::")
    }
}

/// Whether type `t` names `what` anywhere.
pub(super) fn names(ast: &Ast, t: TypeId, what: &str) -> bool {
    let te = &ast.types[t];
    if te
        .ix
        .as_ref()
        .is_some_and(|ix| ix.name.split('.').next() == Some(what))
    {
        return true;
    }
    match &te.kind {
        TypeKind::Unresolved { name, args, .. } | TypeKind::Generic { name, args, .. } => {
            name == what || args.iter().any(|&a| names(ast, a, what))
        }
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| names(ast, a, what))
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => names(ast, *sub, what),
        TypeKind::Ref { sub, pool_name, .. } => {
            pool_name.split('.').next() == Some(what) || names(ast, *sub, what)
        }
        _ => false,
    }
}

/// A member `fn m() { p.a.b }` over var parameter `p`: `__iK_p.a.b`.
pub(super) fn member_path(
    ast: &Ast,
    m: &HandlerMember,
    params: &[Param],
    k: usize,
) -> Option<String> {
    if !m.params.is_empty() {
        return None;
    }
    let NodeKind::Block {
        stmts,
        tail: Some(t),
        ..
    } = &ast.nodes[m.body].kind
    else {
        return None;
    };
    if !stmts.is_empty() {
        return None;
    }
    fn path(ast: &Ast, n: NodeId) -> Option<(String, String)> {
        match &ast.nodes[n].kind {
            NodeKind::Ident { name, .. } if !name.contains("::") => {
                Some((name.clone(), String::new()))
            }
            NodeKind::Dot { obj, name, .. } => {
                let (root, rest) = path(ast, *obj)?;
                Some((root, format!("{rest}.{name}")))
            }
            _ => None,
        }
    }
    let (root, rest) = path(ast, *t)?;
    params
        .iter()
        .any(|p| p.is_var && p.name == root)
        .then(|| format!("{}{rest}", storage(k, &root)))
}

/// `[]`, the empty start of hoisted storage an argument is appended to.
pub(super) fn empty_like(ast: &mut Ast, at: NodeId) -> NodeId {
    let line = ast.nodes.get(at).map_or(Default::default(), |n| n.line);
    ast.new_node(
        NodeKind::ArrayLit {
            elems: Vec::new(),
            fill_val: None,
            fill_count: None,
            cap_expr: None,
        },
        line,
    )
}

pub(super) fn rename_idents(ast: &mut Ast, n: NodeId, renames: &HashMap<String, String>) {
    if let NodeKind::Ident { name, ns } = &mut ast.nodes[n].kind
        && !name.contains("::")
        && let Some(r) = renames.get(name.as_str())
    {
        // The hoisted global is the root namespace's.
        *name = r.clone();
        ns.clear();
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        rename_idents(ast, c, renames);
    }
}

/// The grow-only array a reference type `T[>..]&` refers to.
pub(super) fn grow_ref(ast: &Ast, t: Option<TypeId>) -> Option<TypeId> {
    let TypeKind::Ref { sub, .. } = ast.types[t?].kind else {
        return None;
    };
    matches!(
        ast.types[sub].kind,
        TypeKind::Array {
            akind: crate::token::ArrayKind::Grow,
            ..
        }
    )
    .then_some(sub)
}

/// Where type `t` names instance `g` (`u32 in g.nodes`, `T&<u32 in g.p>`,
/// `Node<g>`), if it does.
pub(super) fn names_at(ast: &Ast, t: TypeId, g: &str) -> Option<crate::diag::Line> {
    let te = &ast.types[t];
    let root = |p: &str| p.split('.').next() == Some(g);
    let or_line = |l: crate::diag::Line| if l.line > 0 { l } else { te.line };
    if let Some(ix) = &te.ix
        && ix.ns.is_empty()
        && root(&ix.name)
    {
        return Some(or_line(ix.at));
    }
    match &te.kind {
        TypeKind::Unresolved { name, ns, args, .. } | TypeKind::Generic { name, ns, args, .. } => {
            if ns.is_empty() && name == g && args.is_empty() {
                return Some(te.line);
            }
            args.iter().find_map(|&a| names_at(ast, a, g))
        }
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().find_map(|&a| names_at(ast, a, g))
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => names_at(ast, *sub, g),
        TypeKind::Ref {
            sub,
            pool_name,
            pool_ns,
            ..
        } => {
            if pool_ns.is_empty() && root(pool_name) {
                let at = ast.surface.pool_at.get(&t).copied().unwrap_or(te.line);
                return Some(or_line(at));
            }
            names_at(ast, *sub, g)
        }
        TypeKind::Variant { adt, .. } => names_at(ast, *adt, g),
        _ => None,
    }
}
