//! Pool identities follow uses in an installation, not unrelated declarations.
use super::bound_capability;
use crate::ast::*;
use crate::clone::children;
use std::collections::HashSet;

fn bound(ast: &Ast, gs: &[GenericParam], c: EffectId) -> bool {
    gs.iter().any(|g| bound_capability(ast, g) == Some(c))
}

fn type_needed(ast: &Ast, t: TypeId, c: EffectId, paths: bool, seen: &mut HashSet<TypeId>) -> bool {
    if !seen.insert(t) {
        return false;
    }
    if paths && super::ambient::type_depends_on(ast, t, c) {
        return true;
    }
    let mut ts = Vec::new();
    match &ast.types[t].kind {
        TypeKind::Unresolved { name, ns, args, .. } | TypeKind::Generic { name, ns, args, .. } => {
            let (leaf, scope, _) = split_name(name, ns);
            if let Some(s) = ast.find_ns(scope) {
                if s.struct_map
                    .get(leaf)
                    .is_some_and(|&i| bound(ast, &ast.structs[i].generics, c))
                    || s.enum_map
                        .get(leaf)
                        .is_some_and(|&i| bound(ast, &ast.enums[i].generics, c))
                    || s.alias_map
                        .get(leaf)
                        .is_some_and(|&i| bound(ast, &ast.aliases[i].generics, c))
                {
                    return true;
                }
                if let Some(&a) = s.alias_map.get(leaf) {
                    ts.push(ast.aliases[a].ty);
                }
            }
            ts.extend(args);
        }
        TypeKind::Struct { st, args, .. } => {
            if bound(ast, &ast.structs[*st].generics, c) {
                return true;
            }
            ts.extend(args);
        }
        TypeKind::Enum { en, args, .. } => {
            if bound(ast, &ast.enums[*en].generics, c) {
                return true;
            }
            ts.extend(args);
        }
        TypeKind::Ref { sub, .. } | TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => {
            ts.push(*sub)
        }
        TypeKind::Variant { adt, .. } => ts.push(*adt),
        TypeKind::Refined { base, .. } => ts.push(*base),
        TypeKind::Fn { args, rets, .. } => {
            ts.extend(args);
            ts.extend(rets);
        }
        _ => {}
    }
    ts.into_iter().any(|t| type_needed(ast, t, c, paths, seen))
}

pub(super) fn needed(ast: &Ast, body: NodeId, c: EffectId) -> bool {
    uses(ast, body, c, true)
}

/// Whether `body` uses a declaration generic over capability `c` (a call,
/// a type, a function value), not counting types naming `c`'s pools.
pub(super) fn generic_needed(ast: &Ast, body: NodeId, c: EffectId) -> bool {
    uses(ast, body, c, false)
}

fn uses(ast: &Ast, body: NodeId, c: EffectId, paths: bool) -> bool {
    let mut todo = vec![body];
    let mut seen = HashSet::new();
    let mut types = HashSet::new();
    while let Some(n) = todo.pop() {
        if !seen.insert(n) {
            continue;
        }
        let mut ts = Vec::new();
        match &ast.nodes[n].kind {
            NodeKind::Ident { name, ns } | NodeKind::Dot { name, ns, .. } => {
                let (leaf, scope, _) = split_name(name, ns);
                if ast
                    .find_ns(scope)
                    .and_then(|s| s.function_map.get(leaf))
                    .is_some_and(|fs| {
                        fs.iter()
                            .any(|&f| bound(ast, &ast.functions[f].generics, c))
                    })
                {
                    return true;
                }
            }
            NodeKind::Call { tyargs, .. } => ts.extend(tyargs),
            NodeKind::VarDecl { ty, .. } => ts.extend(ty),
            NodeKind::AsCast { ty, .. } | NodeKind::StructLit { ty, .. } => ts.push(*ty),
            NodeKind::FunVal { params, .. } => ts.extend(params.iter().filter_map(|p| p.ty)),
            NodeKind::ForLoop {
                var_type, idx_type, ..
            } => {
                ts.extend(var_type);
                ts.extend(idx_type);
            }
            NodeKind::FnDecl(f) => {
                let f = &ast.functions[*f];
                // Capability-generic templates are visited when referenced.
                if f.generics
                    .iter()
                    .any(|g| bound_capability(ast, g).is_some())
                {
                    continue;
                }
                ts.extend(f.params.iter().filter_map(|p| p.ty));
                ts.extend(&f.rets);
                todo.extend(f.body);
            }
            NodeKind::WithExpr {
                handler_name,
                handler_args,
                inline_members,
                body,
                is_inline,
                ..
            } => {
                let cap = if *is_inline {
                    crate::lower_effects::effect_qname(ast, handler_name, "")
                } else if let Some(h) = crate::lower_effects::named_handler(ast, handler_name) {
                    let h = &ast.handlers[h];
                    crate::lower_effects::effect_qname(ast, &h.effect_name, &h.ns)
                } else {
                    String::new()
                };
                todo.extend(handler_args);
                todo.extend(inline_members.iter().map(|m| m.body));
                if cap != ast.effects[c].qname {
                    todo.push(*body);
                }
                continue;
            }
            _ => {}
        }
        if ts
            .into_iter()
            .any(|t| type_needed(ast, t, c, paths, &mut types))
        {
            return true;
        }
        children(ast, n, |child| todo.push(child));
    }
    false
}
