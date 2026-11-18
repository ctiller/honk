//! A call of a bare `excl` member is an excl use of all of the instance's
//! own storage, whatever its body shrinks (effects §3.7, §9.6). honk0 makes
//! that visible to the analysis by starting such a member's operation with
//! a shrink of each array of that storage back to its own length, which
//! changes nothing when it runs.

use crate::ast::*;
use crate::diag::Line;

fn resizable(ast: &Ast, t: Option<TypeId>) -> bool {
    t.is_some_and(|t| {
        matches!(
            ast.types[t].kind,
            TypeKind::Array {
                akind: crate::token::ArrayKind::Grow | crate::token::ArrayKind::GrowShrink,
                ..
            }
        )
    })
}

/// The names of the instance's own arrays: the handler's `var` parameters,
/// and the globals an instance's storage was hoisted to that its members
/// name.
fn own_arrays(ast: &Ast, params: &[Param], members: &[HandlerMember]) -> Vec<String> {
    let mut out: Vec<String> = params
        .iter()
        .filter(|p| p.is_var && resizable(ast, p.ty))
        .map(|p| p.name.clone())
        .collect();
    fn hoisted(ast: &Ast, n: NodeId, out: &mut Vec<String>) {
        if let NodeKind::Ident { name, .. } = &ast.nodes[n].kind
            && name.starts_with("__i")
            && !out.contains(name)
            && let Some(&g) = ast.find_ns("").and_then(|t| t.global_map.get(name))
            && let NodeKind::VarDecl {
                ty, is_var: true, ..
            } = ast.nodes[g].kind
            && resizable(ast, ty)
        {
            out.push(name.clone());
        }
        crate::clone::children(ast, n, |c| hoisted(ast, c, out));
    }
    for m in members {
        hoisted(ast, m.body, &mut out);
    }
    out
}

/// The one member exposing a handler parameter directly as capability
/// storage. An ambiguous or projected parameter has no single member name.
pub fn direct_storage_member(ast: &Ast, members: &[HandlerMember], p: &str) -> Option<String> {
    let mut found = None;
    for m in members {
        if !m.params.is_empty() {
            continue;
        }
        let NodeKind::Block {
            stmts,
            tail: Some(t),
            ..
        } = &ast.nodes[m.body].kind
        else {
            continue;
        };
        if !stmts.is_empty()
            || !matches!(&ast.nodes[*t].kind, NodeKind::Ident { name, .. } if name == p)
        {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some(m.name.clone());
    }
    found
}

/// Where the body first shrinks array `a` by a method call (`a.pop()`, at
/// its receiver), so a diagnostic about the touch lands at that shrink.
fn first_shrink(ast: &Ast, n: NodeId, a: &str) -> Option<Line> {
    if let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name, .. } = &ast.nodes[*callee].kind
        && matches!(name.as_str(), "pop" | "pop_n" | "clear" | "resize")
        && matches!(&ast.nodes[*obj].kind, NodeKind::Ident { name, .. } if name == a)
    {
        return Some(ast.nodes[*obj].line);
    }
    let mut found = None;
    crate::clone::children(ast, n, |c| {
        if found.is_none() {
            found = first_shrink(ast, c, a);
        }
    });
    found
}

/// Gives each bare `excl` member of capability `eff` a body that first
/// shrinks every array of the instance's own storage to its length.
pub fn touch_own_storage(
    ast: &mut Ast,
    eff: Option<EffectId>,
    params: &[Param],
    members: &mut [HandlerMember],
) {
    let Some(e) = eff else { return };
    let bare: Vec<usize> = members
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            ast.effects[e]
                .members
                .iter()
                .any(|d| d.name == m.name && d.excl.as_ref().is_some_and(|p| p.is_empty()))
        })
        .map(|(i, _)| i)
        .collect();
    if bare.is_empty() {
        return;
    }
    let arrays = own_arrays(ast, params, members);
    if arrays.is_empty() {
        return;
    }
    for i in bare {
        let mut stmts = Vec::new();
        for a in &arrays {
            let line = first_shrink(ast, members[i].body, a).unwrap_or(members[i].line);
            let ident = |ast: &mut Ast| {
                ast.new_node(
                    NodeKind::Ident {
                        name: a.clone(),
                        ns: String::new(),
                    },
                    line,
                )
            };
            let recv = ident(ast);
            let callee = ast.new_node(
                NodeKind::Dot {
                    obj: recv,
                    name: "resize".into(),
                    ns: String::new(),
                    incomplete: false,
                },
                line,
            );
            let of = ident(ast);
            let len = ast.new_node(
                NodeKind::Dot {
                    obj: of,
                    name: "len".into(),
                    ns: String::new(),
                    incomplete: false,
                },
                line,
            );
            stmts.push(ast.new_node(
                NodeKind::Call {
                    callee,
                    tyargs: Vec::new(),
                    args: vec![len],
                    trailing: None,
                },
                line,
            ));
        }
        let body = members[i].body;
        members[i].body = ast.new_node(
            NodeKind::Block {
                stmts,
                tail: Some(body),
                broken_at: -1,
            },
            members[i].line,
        );
    }
}
