//! An index or bound type's array must be a grow-only pool member (language
//! §3.11) that no `excl` member covers (effects §3.7): checked at a
//! declaration generic over an instance, where `G.m` names member `m` of
//! `G`'s capability whether or not anything instantiates it.

use crate::ast::*;
use crate::diag::{Diagnostic, Line};

/// The types a declaration's signature is built from.
fn decl_types(ast: &Ast) -> Vec<(Vec<GenericParam>, Vec<TypeId>)> {
    let mut out = Vec::new();
    for al in &ast.aliases {
        out.push((al.generics.clone(), vec![al.ty]));
    }
    for st in &ast.structs {
        out.push((
            st.generics.clone(),
            st.fields.iter().filter_map(|f| f.ty).collect(),
        ));
    }
    for sf in &ast.functions {
        let mut ts: Vec<TypeId> = sf.params.iter().filter_map(|p| p.ty).collect();
        ts.extend(sf.rets.iter().copied());
        out.push((sf.generics.clone(), ts));
    }
    out
}

/// The index types within `t`, outermost first.
fn indexed(ast: &Ast, t: TypeId, out: &mut Vec<TypeId>) {
    let te = &ast.types[t];
    if te.ix.is_some() {
        out.push(t);
    }
    match &te.kind {
        TypeKind::Unresolved { args, .. }
        | TypeKind::Generic { args, .. }
        | TypeKind::Struct { args, .. }
        | TypeKind::Enum { args, .. } => {
            for &a in args {
                indexed(ast, a, out);
            }
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            indexed(ast, *sub, out)
        }
        _ => {}
    }
}

fn grow_only_ref(ast: &Ast, t: TypeId) -> bool {
    let TypeKind::Ref { sub, .. } = ast.types[t].kind else {
        return false;
    };
    matches!(
        ast.types[sub].kind,
        TypeKind::Array {
            akind: crate::token::ArrayKind::Grow,
            ..
        }
    )
}

/// True if a generic declaration's index type names a member that is not
/// a grow-only pool member.
pub fn check_index_pools(ast: &mut Ast) -> bool {
    let mut bad: Option<(Line, String)> = None;
    'decls: for (generics, types) in decl_types(ast) {
        if generics.is_empty() {
            continue;
        }
        let mut ix_types = Vec::new();
        for t in types {
            indexed(ast, t, &mut ix_types);
        }
        for t in ix_types {
            let ix = ast.types[t].ix.as_ref().unwrap();
            let parts: Vec<&str> = ix.name.split('.').collect();
            let [x, m, ..] = parts[..] else {
                continue;
            };
            let x = x.rsplit("::").next().unwrap_or(x);
            let Some(cap) = generics
                .iter()
                .find(|g| g.name == x)
                .and_then(|g| crate::instances::bound_capability(ast, g))
            else {
                continue;
            };
            let cap_name = ast.effects[cap].name.clone();
            let member = ast.effects[cap].members.iter().find(|d| d.name == m);
            // "`a` names a pool member of a capability instance" (§3.11):
            // the member `X.m` itself, which the capability declares.
            let msg = if parts.len() > 2 {
                format!(
                    "the array of an index type must be a pool member of a capability instance, and {} is a path under {x}.{m} (§3.11)",
                    ix.name
                )
            } else if let Some(member) = member {
                let ret = member.rets.first().copied();
                if ret.is_some_and(|r| grow_only_ref(ast, r)) {
                    // Indexed pools never shrink, judged at the type
                    // (effects §3.7).
                    let cover = ast.effects[cap].members.iter().find_map(|d| match &d.excl {
                        Some(ps) if ps.is_empty() => Some("excl".to_string()),
                        Some(ps) if ps.iter().any(|p| p == m) => Some(format!("excl({m})")),
                        _ => None,
                    });
                    let Some(c) = cover else { continue };
                    let at = if ix.at.line > 0 {
                        ix.at
                    } else {
                        ast.types[t].line
                    };
                    bad = Some((
                        at,
                        format!(
                            "an index type names {x}.{m}, so {x}.{m} never shrinks: {c} cannot cover it"
                        ),
                    ));
                    break 'decls;
                }
                let shown = ret.map_or_else(String::new, |r| {
                    let mut s = String::new();
                    crate::dump::dump_type(ast, r, &mut s, usize::MAX);
                    format!(", and {x}.{m} returns {s}")
                });
                format!(
                    "the array of an index type must be a grow-only pool member, one returning T[>..]&{shown} (§3.11)"
                )
            } else {
                format!(
                    "the array of an index type must be a pool member of a capability instance, and {x}'s capability {cap_name} has no member {m} (§3.11)"
                )
            };
            let at = if ix.at.line > 0 {
                ix.at
            } else {
                ast.types[t].line
            };
            bad = Some((at, msg));
            break 'decls;
        }
    }
    let Some((at, msg)) = bad else {
        return false;
    };
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
    true
}
