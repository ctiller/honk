//! Constant expressions (language §3.1): which global initializers make a
//! named constant, so that a `const for` may list the global (§6.5).

use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    /// Whether `e` is a constant expression: a literal, negated or cast; an
    /// integer expression of them; a named constant; or a fill, struct, or
    /// array literal of constant expressions. Float arithmetic is none.
    pub fn const_expr(&self, e: NodeId, depth: u32) -> bool {
        if depth > 64 {
            return false;
        }
        let d = depth + 1;
        match &self.ast.nodes[e].kind {
            NodeKind::IntLit { .. }
            | NodeKind::FltLit { .. }
            | NodeKind::StrLit { .. }
            | NodeKind::BoolLit(_) => true,
            NodeKind::Unary { expr, .. } | NodeKind::AsCast { expr, .. } => {
                self.const_expr(*expr, d)
            }
            NodeKind::Binary { lhs, rhs, .. } => {
                !self.float_arith(e) && self.const_expr(*lhs, d) && self.const_expr(*rhs, d)
            }
            NodeKind::Ident { name, ns } => self
                .named_constant_init(name, ns)
                .is_some_and(|init| self.const_expr(init, d)),
            NodeKind::ArrayLit {
                elems,
                fill_val,
                cap_expr: None,
                ..
            } => {
                elems.iter().all(|&x| self.const_expr(x, d))
                    && fill_val.is_none_or(|f| self.const_expr(f, d))
            }
            NodeKind::StructLit { inits, .. } => inits.iter().all(|fi| self.const_expr(fi.val, d)),
            _ => false,
        }
    }

    /// The initializer of the `let` or `const` global `name`, if it has one.
    pub fn named_constant_init(&self, name: &str, ns: &str) -> Option<NodeId> {
        let g = self.ast.lookup_global(name, ns)?;
        match &self.ast.nodes[g].kind {
            NodeKind::VarDecl {
                is_var: false,
                inits,
                ..
            } if inits.len() == 1 => Some(inits[0]),
            _ => None,
        }
    }

    /// Whether `e` is float arithmetic: an operator with a float literal
    /// among its operands (§3.1).
    pub fn float_arith(&self, e: NodeId) -> bool {
        fn has_float(ast: &Ast, n: NodeId) -> bool {
            if matches!(ast.nodes[n].kind, NodeKind::FltLit { .. }) {
                return true;
            }
            let mut found = false;
            crate::clone::children(ast, n, |c| found = found || has_float(ast, c));
            found
        }
        matches!(self.ast.nodes[e].kind, NodeKind::Binary { .. }) && has_float(self.ast, e)
    }
}
