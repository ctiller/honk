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
                let cond = refinements::predicate_value(ast, pred, &p.name);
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

/// Records the functions a parameter's type may refine or limit (an
/// untyped or a generic one may), whose arguments' conversions the evidence
/// judge counts as obligations, and those whose one result's does not
/// (typecheck/resources/evidence_judge.rs).
pub(super) fn record_refined(ast: &mut Ast) {
    for f in 0..ast.functions.len() {
        let sf = &ast.functions[f];
        let refined = sf.params.iter().any(|p| match p.ty {
            None => true,
            Some(ty) => conv_obliges(ast, ty, &sf.ns),
        });
        if refined {
            ast.surface.refined_params.insert(f);
        }
        if sf
            .contracts
            .iter()
            .all(|c| c.kind == crate::ast::ContractKind::Ensures)
        {
            ast.surface.quiet_calls.insert(f);
        }
        if let [ret] = sf.rets[..]
            && !conv_obliges(ast, ret, &sf.ns)
        {
            ast.surface.free_results.insert(f);
        }
    }
}

/// Whether converting a value to type `ty` may oblige: `ty` may be refined,
/// or is a limited array (a capacity check, language §3.3) or a
/// pool-relative reference, optional or not (an offset check, §3.9).
fn conv_obliges(ast: &Ast, ty: TypeId, ns: &str) -> bool {
    may_refine(ast, ty, ns) || limited(ast, ty, ns, &mut HashSet::new())
}

fn limited(ast: &Ast, ty: TypeId, ns: &str, seen: &mut HashSet<TypeId>) -> bool {
    if !seen.insert(ty) {
        return false;
    }
    match &ast.types[ty].kind {
        TypeKind::Array { akind, .. } => *akind == crate::token::ArrayKind::Limited,
        TypeKind::Ref {
            len_storage: Some(_),
            ..
        } => true,
        TypeKind::Ref { sub, .. } | TypeKind::Refined { base: sub, .. } => {
            limited(ast, *sub, ns, seen)
        }
        TypeKind::Unresolved { name, ns: q, .. } => {
            let lookup = if q.is_empty() { ns } else { q };
            crate::resolve::lookup_alias(ast, name, lookup, false)
                .is_some_and(|a| limited(ast, ast.aliases[a].ty, &ast.aliases[a].ns, seen))
        }
        _ => false,
    }
}

fn may_refine(ast: &Ast, ty: TypeId, ns: &str) -> bool {
    if let TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } | TypeKind::Array { sub, .. } =
        ast.types[ty].kind
        && may_refine(ast, sub, ns)
    {
        return true;
    }
    matches!(
        ast.types[ty].kind,
        TypeKind::Generic { .. } | TypeKind::Refined { .. }
    ) || !refinements::predicates(ast, ty, ns, &mut HashSet::new()).is_empty()
        || refinements::generic_alias(ast, ty, ns, &mut HashSet::new())
}
