//! Checked argument destinations use unrefined forwarding formals.
use super::*;

pub(super) fn has_parameters(ast: &Ast, f: FnId) -> bool {
    let sf = &ast.functions[f];
    sf.params
        .iter()
        .filter_map(|p| p.ty)
        .any(|ty| !refinements::predicates(ast, ty, &sf.ns, &mut HashSet::new()).is_empty())
}

fn base(ast: &Ast, ty: TypeId, ns: &str, seen: &mut HashSet<TypeId>) -> TypeId {
    if !seen.insert(ty) {
        return ty;
    }
    match &ast.types[ty].kind {
        TypeKind::Refined { base: inner, .. } => base(ast, *inner, ns, seen),
        TypeKind::Unresolved { name, ns: q, .. } | TypeKind::Generic { name, ns: q, .. } => {
            if matches!(&ast.types[ty].kind, TypeKind::Generic { args, .. } if args.is_empty()) {
                return ty;
            }
            let lookup = if q.is_empty() { ns } else { q };
            crate::resolve::lookup_alias(ast, name, lookup, false)
                .filter(|&a| ast.aliases[a].generics.is_empty())
                .map(|a| base(ast, ast.aliases[a].ty, &ast.aliases[a].ns, seen))
                .unwrap_or(ty)
        }
        _ => ty,
    }
}

pub(super) fn checks(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    f: FnId,
    at: NodeId,
    site: Line,
) -> Vec<NodeId> {
    let sf = ast.functions[f].clone();
    let mut stmts = vec![];
    for p in &sf.params {
        let Some(ty) = p.ty else { continue };
        let predicates = refinements::predicates(ast, ty, &sf.ns, &mut HashSet::new());
        if predicates.is_empty() {
            continue;
        }
        if refinements::generic_alias(ast, ty, &sf.ns, &mut HashSet::new()) {
            checks.errors.push((
                at,
                "runtime generic refined aliases require a concrete refinement type".to_owned(),
            ));
            continue;
        }
        for pred in predicates {
            if checks.evaluable(ast, pred, &sf.ns, at) {
                let cond = clone_tree(ast, pred);
                refinements::rename_it(ast, cond, &p.name);
                // Only the predicate's own local evidence covers its calls.
                checks.walk(ast, cond, &sf.ns, None);
                stmts.push(check(ast, cond, "refinement contract failed", site));
            }
        }
    }
    stmts
}

pub(super) fn unrefine_formals(ast: &mut Ast, f: FnId) {
    let sf = ast.functions[f].clone();
    for (i, p) in sf.params.iter().enumerate() {
        if let Some(ty) = p.ty {
            ast.functions[f].params[i].ty = Some(base(ast, ty, &sf.ns, &mut HashSet::new()));
        }
    }
}
