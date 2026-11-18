use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    /// Context supplied by siblings to empty arrays or defaulted calls.
    pub(super) fn sibling_context(&self, x: NodeId, joined: Option<TypeId>) -> Option<TypeId> {
        let mut tails = Vec::new();
        self.branch_tails(x, &mut tails);
        if tails
            .iter()
            .any(|&t| self.is_untyped_empty_array(self.ast.nodes[t].expr_type))
            && joined.is_some_and(|t| !self.is_untyped_empty_array(Some(t)))
        {
            return joined;
        }
        let defaulted = |n: NodeId| self.defaulted_calls.contains(&n);
        if !tails.iter().any(|&t| defaulted(t)) {
            return None;
        }
        tails.into_iter().filter(|&t| !defaulted(t)).find_map(|t| {
            let ty = self.ast.nodes[t].expr_type?;
            let ty = self.ast.types[ty].ref_sub().unwrap_or(ty);
            (!matches!(self.ast.types[ty].kind, TypeKind::Void)).then_some(ty)
        })
    }

    fn branch_tails(&self, x: NodeId, out: &mut Vec<NodeId>) {
        match &self.ast.nodes[x].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.branch_tails(*then_b, out);
                if let Some(e) = else_b {
                    self.branch_tails(*e, out);
                }
            }
            NodeKind::MatchExpr { arms, .. } => {
                for b in arms.iter().filter_map(|a| a.body) {
                    self.branch_tails(b, out);
                }
            }
            NodeKind::EarlyBlock(body) => {
                self.branch_tails(*body, out);
                self.break_tails(x, out);
            }
            NodeKind::LoopExpr { .. } => self.break_tails(x, out),
            NodeKind::Block { tail: Some(t), .. } => self.branch_tails(*t, out),
            NodeKind::Block { .. } => {}
            _ => out.push(x),
        }
    }

    fn break_tails(&self, x: NodeId, out: &mut Vec<NodeId>) {
        for &br in &self.ast.nodes[x].breaks {
            if let NodeKind::Break(Some(value)) = self.ast.nodes[br].kind {
                self.branch_tails(value, out);
            }
        }
    }

    pub(super) fn check_empty_break_context(&mut self, x: NodeId, v: &Val) {
        if self.argpath == Some(x) || !self.is_untyped_empty_array(v.ty) {
            return;
        }
        for br in self.ast.nodes[x].breaks.clone() {
            if let NodeKind::Break(Some(value)) = self.ast.nodes[br].kind {
                self.error(value, "cannot infer array element type");
            }
        }
    }
}
