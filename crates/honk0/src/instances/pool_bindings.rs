//! Region entry binds a pool's global identity to its actual local storage.
use super::{Ctx, util::*};
use crate::ast::*;

impl Ctx<'_> {
    pub(super) fn bind_pool(
        &mut self,
        global: String,
        shown: String,
        capability: String,
        ty: TypeId,
        value: NodeId,
    ) -> NodeId {
        let init = empty_like(self.ast, value);
        self.hoist(global.clone(), Some(ty), init);
        self.show(global.clone(), shown.clone());
        let local = format!("{global}__b");
        self.show(local.clone(), shown);
        self.ast
            .surface
            .pool_capabilities
            .insert(global.clone(), capability);
        self.ast
            .surface
            .borrowed_pools
            .insert(local.clone(), global);
        self.ast.new_node(
            NodeKind::VarDecl {
                is_var: false,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![local],
                ns: String::new(),
                ty: None,
                inits: vec![value],
                doc: String::new(),
            },
            self.ast.nodes[value].line,
        )
    }

    pub(super) fn inline_pool_bindings(
        &mut self,
        k: usize,
        capability: Option<EffectId>,
        members: &[HandlerMember],
    ) -> Vec<(String, NodeId, TypeId)> {
        let Some(c) = capability else {
            return Vec::new();
        };
        let mut bindings = Vec::new();
        for m in members {
            if !m.params.is_empty() {
                continue;
            }
            let Some(t) = self.ast.effects[c]
                .members
                .iter()
                .find(|d| d.name == m.name && !d.is_effect)
                .and_then(|d| d.rets.first())
                .copied()
                .and_then(|t| grow_ref(self.ast, Some(t)))
            else {
                continue;
            };
            let NodeKind::Block {
                stmts,
                tail: Some(value),
                ..
            } = &self.ast.nodes[m.body].kind
            else {
                continue;
            };
            if !stmts.is_empty() || !matches!(self.ast.nodes[*value].kind, NodeKind::Ident { .. }) {
                continue;
            }
            self.insts[k]
                .pools
                .insert(m.name.clone(), super::spec::storage(k, &m.name));
            bindings.push((m.name.clone(), *value, t));
        }
        bindings
    }
}
