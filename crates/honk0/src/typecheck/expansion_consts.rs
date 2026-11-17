//! Constant expressions (language §3.1): which global initializers make a
//! named constant, so that a `const for` may list the global (§6.5).

use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    /// Whether `e` is a constant expression: a literal, negated or cast; an
    /// arithmetic expression of them; a named constant; or a fill, struct,
    /// or array literal of constant expressions.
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
                self.const_expr(*lhs, d) && self.const_expr(*rhs, d)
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

    pub fn computed_float_constant(
        &mut self,
        init: NodeId,
        def: VarDefId,
        at: NodeId,
    ) -> Option<NodeId> {
        if !self.ast.vardefs[def].const_flt
            || !self.constant_computation(init)
            || !self.const_expr(init, 0)
        {
            return None;
        }
        let val = self.ast.vardefs[def].const_fval;
        let attr = String::new();
        let line = self.ast.nodes[at].line;
        Some(self.ast.new_node(NodeKind::FltLit { val, attr }, line))
    }

    /// Computed initializers use the value cached by declaration checking.
    /// Literal initializers retain their spelling for destination rounding.
    fn constant_computation(&self, e: NodeId) -> bool {
        match self.ast.nodes[e].kind {
            NodeKind::Binary { .. } => true,
            NodeKind::Unary { expr, .. } | NodeKind::AsCast { expr, .. } => {
                self.constant_computation(expr)
            }
            _ => false,
        }
    }
}
