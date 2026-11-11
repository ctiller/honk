//! Select functions requiring borrower flow from typed linear-owner accesses.
use super::state::*;
use crate::ast::*;
impl TypeCheck<'_> {
    pub fn record_resource_borrowers(&mut self, n: NodeId) {
        let ty = match self.ast.nodes[n].kind {
            NodeKind::Dot { .. } | NodeKind::Index { .. } => self.ast.nodes[n].expr_type,
            _ => self.ast.nodes[n].vdef.and_then(|v| self.ast.vardefs[v].ty),
        };
        let Some(t) = ty else {
            return;
        };
        if !matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            && super::resources::is_linear(self.ast, t)
            && let Some(spec) = self.cur_real_frame().spec
        {
            self.ast.surface.resource_borrow_functions.insert(spec);
        }
    }
}
