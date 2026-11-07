use crate::ast::*;

/// A `become` self call to turn into a step of the loop.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tail {
    pub call: NodeId,
    /// Inside a loop of the body's own, which the step leaves by `break`.
    pub in_loop: bool,
    /// The innermost such loop.
    pub inner: NodeId,
}

pub fn diverges(ast: &Ast, n: NodeId) -> bool {
    crate::optimize::Optimizer::jumps(ast, n)
        || matches!(&ast.nodes[n].kind, NodeKind::Block { stmts, tail: None, .. } if stmts.last().is_some_and(|&l| diverges(ast, l)))
}
