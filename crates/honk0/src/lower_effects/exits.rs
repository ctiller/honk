//! Control-body exits (effects §3.1, §3.2): `resume e` and `become f(x)`
//! return from the member's function, and `unwind e` returns from the
//! region's synthetic function `__region_N` (language §7.9).

use crate::ast::*;
use crate::clone::children;
use crate::parser::capability::{EXIT_BECOME, EXIT_RESUME, EXIT_UNWIND};

/// Whether `n` holds an exit marked `marker` outside nested functions.
pub fn has_exit(ast: &Ast, n: NodeId, marker: &str) -> bool {
    if let NodeKind::Return { from, .. } = &ast.nodes[n].kind
        && from == marker
    {
        return true;
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return false;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter().any(|c| has_exit(ast, c, marker))
}

/// Rewrites the exits in a member body copy: `resume`/`become` to plain
/// returns, `unwind` to `return … from region`.
pub fn rewrite_exits(ast: &mut Ast, n: NodeId, region: &str) {
    become_never(ast, n);
    if let NodeKind::Return { from, ns, .. } = &mut ast.nodes[n].kind {
        if from == EXIT_RESUME || from == EXIT_BECOME {
            from.clear();
        } else if from == EXIT_UNWIND {
            *from = region.to_string();
            ns.clear();
        }
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        rewrite_exits(ast, c, region);
    }
}

/// `become f(x)` outside a handler is a tail call (language §7.12).
pub fn lower_become(ast: &mut Ast) {
    for n in 0..ast.nodes.len() {
        become_never(ast, n);
        // The mark stays in `ns` (unread while `from` is empty): only a
        // `become` self call is a tail call the optimizer turns into a loop.
        if let NodeKind::Return { from, ns, .. } = &mut ast.nodes[n].kind
            && from == EXIT_BECOME
        {
            from.clear();
            *ns = EXIT_BECOME.into();
        }
    }
}

/// `become abort(msg)` (or `exit`) never returns, so it is that call.
fn become_never(ast: &mut Ast, n: NodeId) {
    let NodeKind::Return { vals, from, .. } = &ast.nodes[n].kind else {
        return;
    };
    if from != EXIT_BECOME || vals.len() != 1 {
        return;
    }
    let v = vals[0];
    if let NodeKind::Call { callee, .. } = &ast.nodes[v].kind
        && let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind
        && matches!(split_name(name, ns), ("abort" | "exit", "Abort" | "", _))
    {
        ast.nodes[n].kind = ast.nodes[v].kind.clone();
    }
}
