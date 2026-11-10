//! Select functions requiring borrower flow from typed linear-owner accesses.
use super::state::*;
use crate::ast::*;
impl TypeCheck<'_> {
    pub fn record_resource_borrowers(&mut self, n: NodeId) {
        let Some(v) = self.ast.nodes[n].vdef else {
            return;
        };
        let Some(t) = self.ast.vardefs[v].ty else {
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
