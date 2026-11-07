//! Pools an instance's handler borrows (effects §3.7). Index types and
//! specializations name such a pool by its instance's global, as they name
//! an owned one; here that global is a `gs_rref` slot rather than an array,
//! and the `with` region binds it to the lent array on entry (the region's
//! reference to it, `__iK_p__b`) and puts it back on every exit.

use super::*;

impl CodeGen<'_> {
    /// Declares global `d` as a borrowed pool's slot, if it is one.
    pub fn borrowed_pool_decl(&mut self, d: VarDefId, name: &str) -> bool {
        let gname = &self.ast.vardefs[d].name;
        if !self.ast.surface.borrowed_pools.values().any(|g| g == gname) {
            return false;
        }
        self.gblock.push_str(&format!("    gs_rref {name};\n"));
        let slot = format!("GS_GL->{name}");
        self.gnames.insert(d, format!("(*{slot}.hdr)"));
        self.gstks.insert(d, format!("({slot}.stk)"));
        self.gpoolrefs.insert(d, slot);
        true
    }

    /// After local `d` is bound: if it is a region's reference to a pool
    /// its handler borrows, the pool's slot refers where it does until
    /// the region ends.
    pub fn bind_borrowed_pool(&mut self, d: VarDefId, line: Line) {
        let Some(gname) = self
            .ast
            .surface
            .borrowed_pools
            .get(&self.ast.vardefs[d].name)
        else {
            return;
        };
        let Some(gd) = self
            .ast
            .lookup_global(gname, "")
            .and_then(|g| self.ast.nodes[g].defs.first().copied())
        else {
            return;
        };
        let slot = self.gpoolrefs[&gd].clone();
        let r = self.var_loc(d).s;
        let prev = self.t();
        self.l(format!("gs_rref {prev} = {slot};"));
        self.l(format!("{slot} = {r};"));
        self.ast.nodes.push(Node::new(
            NodeKind::Block {
                stmts: Vec::new(),
                tail: None,
                broken_at: -1,
            },
            line,
        ));
        let restore = self.ast.nodes.len() - 1;
        self.poolrestores
            .insert(restore, format!("{slot} = {prev};"));
        self.register_defer(restore);
    }
}
