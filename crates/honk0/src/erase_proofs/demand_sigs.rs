//! An implementation `fn` or `spec fn` against its demand (proofs §4.4): one
//! with the demand's parameter types implements it and must match its
//! result type, and may state no `requires` the demand's do not imply.

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::dump::{expr_str, type_str};

/// Whether `t` has demand `d`'s written parameter types; a function of its
/// name with others is a distinct overload. (A generic declaration's types
/// name its own type parameters, so only their count is compared.)
pub(super) fn same_params(ast: &Ast, d: FnId, t: FnId) -> bool {
    let (a, b) = (&ast.functions[d], &ast.functions[t]);
    if a.params.len() != b.params.len() {
        return false;
    }
    let a_braced = a.generics.iter().filter(|g| g.braced).count();
    let b_braced = b.generics.iter().filter(|g| g.braced).count();
    let a_tygens = a.generics.len() - a_braced;
    let b_tygens = b.generics.len() - b_braced;
    if a_braced != b_braced || a_tygens != b_tygens {
        return false;
    }
    if a_tygens > 0 {
        return true;
    }
    a.params
        .iter()
        .zip(&b.params)
        .all(|(p, q)| match (p.ty, q.ty) {
            (Some(x), Some(y)) => type_str(ast, x) == type_str(ast, y),
            (x, y) => x.is_none() && y.is_none(),
        })
}

/// Reports implementation `t` of demand `d` if its result type differs or
/// it adds a `requires`. Implication is judged as written: a `requires` the
/// demand states too is implied, and so is any when the demand has its
/// own `requires` (which implies which is not judged here).
pub(super) fn check_impl(ast: &mut Ast, d: FnId, t: FnId) {
    let (a, b) = (&ast.functions[d], &ast.functions[t]);
    if !a.generics.is_empty() || !b.generics.is_empty() {
        return;
    }
    let rets =
        |f: &SFunction| -> Vec<String> { f.rets.iter().map(|&r| type_str(ast, r)).collect() };
    let requires = |f: &SFunction| -> Vec<String> {
        f.contracts
            .iter()
            .filter(|c| matches!(c.kind, ContractKind::Requires))
            .map(|c| expr_str(ast, c.expr))
            .collect()
    };
    let what = if rets(a) != rets(b) {
        "has a result type that does not match its demand"
    } else if requires(a).is_empty() && !requires(b).is_empty() {
        "adds a requires clause not implied by its demand"
    } else {
        return;
    };
    let at = b.name_at;
    let msg = format!("implementation of '{}' {what}", b.name);
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
}

/// The block functions around nested function `f`'s body: those declared
/// in a function enclosing it (their blocks are not tracked here).
pub(super) fn outer_locals(ast: &Ast, f: FnId) -> Vec<String> {
    let mut outers = Vec::new();
    let mut o = ast.functions[f].outer;
    while let Some(g) = o {
        outers.push(g);
        o = ast.functions[g].outer;
    }
    if outers.is_empty() {
        return Vec::new();
    }
    ast.functions
        .iter()
        .filter(|g| g.is_nested && g.outer.is_some_and(|x| outers.contains(&x)))
        .map(|g| g.name.clone())
        .collect()
}
