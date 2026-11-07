//! Generic aliases over plain types (`type B<T> = Box<T>;`): aliases are
//! transparent (language §3.2), so a use `B<i64>` is the alias's target with
//! its generics replaced by the use's arguments.

use crate::ast::{AliasId, Ast, TypeId, TypeKind};

/// Whether every generic of alias `aid` stands for a type (none is bound by
/// a capability: those are an instance's, specialized before typechecking).
pub fn plain_generics(ast: &Ast, aid: AliasId) -> bool {
    let gens = &ast.aliases[aid].generics;
    !gens.is_empty()
        && gens.iter().all(|g| {
            !g.bound
                .is_some_and(|b| super::resolve::names_capability(ast, b))
        })
}

/// `t` with each generic named in `map` replaced by its argument, cloning
/// only the types that change.
pub fn subst_generics(ast: &mut Ast, t: TypeId, map: &[(String, TypeId)]) -> TypeId {
    let mut te = ast.types[t].clone();
    let mut changed = false;
    let mut sub = |ast: &mut Ast, x: &mut TypeId| {
        let y = subst_generics(ast, *x, map);
        changed |= y != *x;
        *x = y;
    };
    match &mut te.kind {
        TypeKind::Generic { name, ns, args, .. } if ns.is_empty() && args.is_empty() => {
            if let Some((_, a)) = map.iter().find(|(g, _)| g == name) {
                let a = *a;
                if te.cq && !ast.types[a].cq {
                    return ast.const_of(a);
                }
                return a;
            }
        }
        TypeKind::Unresolved { args, .. }
        | TypeKind::Generic { args, .. }
        | TypeKind::Struct { args, .. }
        | TypeKind::Enum { args, .. } => args.iter_mut().for_each(|a| sub(ast, a)),
        TypeKind::Array { sub: s, .. }
        | TypeKind::Slice { sub: s }
        | TypeKind::Ref { sub: s, .. }
        | TypeKind::Variant { adt: s, .. }
        | TypeKind::Refined { base: s, .. } => sub(ast, s),
        TypeKind::Fn { args, rets, .. } => args
            .iter_mut()
            .chain(rets.iter_mut())
            .for_each(|a| sub(ast, a)),
        _ => {}
    }
    if !changed {
        return t;
    }
    ast.types.push(te);
    ast.types.len() - 1
}
