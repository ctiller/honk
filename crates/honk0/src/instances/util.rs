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

pub(super) fn is_static(ast: &Ast, n: NodeId) -> bool {
    match &ast.nodes[n].kind {
        NodeKind::Ident { .. } | NodeKind::Call { .. } => false,
        _ => {
            let mut ok = true;
            children(ast, n, |c| ok &= is_static(ast, c));
            ok
        }
    }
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

/// `g.append(a)`.
pub(super) fn append_to(ast: &mut Ast, g: &str, a: NodeId) -> NodeId {
    let line = ast.nodes[a].line;
    let obj = ast.new_node(
        NodeKind::Ident {
            name: g.to_string(),
            ns: String::new(),
        },
        line,
    );
    let callee = ast.new_node(
        NodeKind::Dot {
            obj,
            name: "append".into(),
            ns: String::new(),
            incomplete: false,
        },
        line,
    );
    ast.new_node(
        NodeKind::Call {
            callee,
            tyargs: Vec::new(),
            args: vec![a],
            trailing: None,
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

/// `State {}` given for a parameter of type `State<T>` is a `State<T>`
/// literal: a global's initializer has no expected type to infer it from.
pub(super) fn adopt_type(ast: &mut Ast, a: NodeId, t: TypeId) {
    let NodeKind::StructLit { ty, .. } = &ast.nodes[a].kind else {
        return;
    };
    // (Both are resolved to structs by now.)
    let same = match (&ast.types[*ty].kind, &ast.types[t].kind) {
        (
            TypeKind::Struct {
                st: s1, args: a1, ..
            },
            TypeKind::Struct {
                st: s2, args: a2, ..
            },
        ) => s1 == s2 && a1.is_empty() && !a2.is_empty(),
        _ => false,
    };
    if same && let NodeKind::StructLit { ty, .. } = &mut ast.nodes[a].kind {
        *ty = t;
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

pub(super) fn is_array(ast: &Ast, t: Option<TypeId>) -> bool {
    t.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Array { .. }))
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
