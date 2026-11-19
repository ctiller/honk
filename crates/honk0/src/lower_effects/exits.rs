//! Control-body exits (effects §3.1, §3.2): `resume e` and `become f(x)`
//! return from the member's function, and `unwind e` returns from the
//! region's synthetic function `__region_N` (language §7.9).

use crate::ast::*;
use crate::clone::children;
use crate::parser::capability::{EXIT_BECOME, EXIT_RESUME, EXIT_UNWIND};

/// Preserve namespace lookup before handler specialization removes templates.
/// Copies retain the source node's origin, so they share this static binding.
pub fn bind_return_targets(ast: &mut Ast) {
    for n in 0..ast.nodes.len() {
        let NodeKind::Return { from, ns, .. } = &ast.nodes[n].kind else {
            continue;
        };
        if from.is_empty() {
            continue;
        }
        let targets = ast
            .lookup_functions_in(from, ns, ast.std_at(ast.nodes[n].line))
            .to_vec();
        if !targets.is_empty() {
            ast.surface
                .return_targets
                .insert(crate::clone::origin_of(ast, n), targets);
        }
    }
}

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

/// Whether a region's value is all literals: its body's tail and every
/// `unwind` value in `members` (language §6.4 rule 5, the unwinds counting
/// as branches), so it adapts to its destination.
pub fn literal_region(ast: &Ast, members: &[HandlerMember], body: NodeId) -> bool {
    let mut vals = Vec::new();
    for m in members {
        unwind_values(ast, m.body, &mut vals);
    }
    let tail = match &ast.nodes[body].kind {
        NodeKind::Block { tail, .. } => *tail,
        _ => None,
    };
    tail.is_some_and(|t| adapts(ast, t))
        && vals.into_iter().all(|v| v.is_some_and(|v| adapts(ast, v)))
}

/// The value of each `unwind` in `n` outside nested functions.
fn unwind_values(ast: &Ast, n: NodeId, out: &mut Vec<Option<NodeId>>) {
    if let NodeKind::Return { vals, from, .. } = &ast.nodes[n].kind
        && from == EXIT_UNWIND
    {
        out.push(if vals.len() == 1 { Some(vals[0]) } else { None });
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        unwind_values(ast, c, out);
    }
}

/// Whether `n` is literal-like: a numeric literal, or branches and
/// arithmetic all of them (language §6.4).
fn adapts(ast: &Ast, n: NodeId) -> bool {
    use crate::token::TType as T;
    match &ast.nodes[n].kind {
        NodeKind::IntLit { .. } | NodeKind::FltLit { .. } => true,
        NodeKind::Unary { op, expr } => matches!(op, T::Minus | T::BitNot) && adapts(ast, *expr),
        NodeKind::Binary { op, lhs, rhs } => match op {
            T::Shl | T::Shr => adapts(ast, *lhs),
            T::Plus | T::Minus | T::Mul | T::Div | T::Mod | T::BitAnd | T::BitOr | T::Xor => {
                adapts(ast, *lhs) && adapts(ast, *rhs)
            }
            _ => false,
        },
        NodeKind::Block {
            stmts,
            tail: Some(t),
            ..
        } => stmts.is_empty() && adapts(ast, *t),
        NodeKind::IfExpr {
            then_b,
            else_b: Some(e),
            ..
        } => adapts(ast, *then_b) && adapts(ast, *e),
        NodeKind::MatchExpr { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| a.body.is_some_and(|b| adapts(ast, b)))
        }
        _ => false,
    }
}
