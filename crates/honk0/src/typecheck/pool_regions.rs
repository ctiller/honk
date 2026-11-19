//! Pool-dependent values are scoped to their handler installation (§3.7).
use std::collections::{BTreeSet, HashSet};

use super::state::*;
use crate::ast::*;

impl TypeCheck<'_> {
    fn pools_in_type(
        &mut self,
        t: TypeId,
        seen: &mut HashSet<TypeId>,
        pools: &mut BTreeSet<VarDefId>,
    ) {
        if !seen.insert(t) {
            return;
        }
        if let Some(p) = self.ast.types[t].ix.as_ref().and_then(|ix| ix.arr) {
            pools.insert(p);
        }
        match self.ast.types[t].kind.clone() {
            TypeKind::Ref { sub, pool, .. } => {
                pools.extend(pool);
                self.pools_in_type(sub, seen, pools);
            }
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => {
                self.pools_in_type(sub, seen, pools)
            }
            TypeKind::Variant { adt, .. } => self.pools_in_type(adt, seen, pools),
            TypeKind::Struct { .. } => {
                let i = self.get_struct_inst(t);
                for field in self.ast.structinsts[i].ftypes.clone().into_iter().flatten() {
                    self.pools_in_type(field, seen, pools);
                }
            }
            TypeKind::Enum { .. } => {
                let i = self.get_enum_inst(t);
                for field in self.ast.enuminsts[i]
                    .vftypes
                    .clone()
                    .into_iter()
                    .flatten()
                    .flatten()
                {
                    self.pools_in_type(field, seen, pools);
                }
            }
            _ => {}
        }
    }

    pub fn check_pool_installation(&mut self, b: NodeId) {
        if self.ast.surface.pool_capabilities.is_empty() {
            return;
        }
        let NodeKind::Block { stmts, .. } = &self.ast.nodes[b].kind else {
            return;
        };
        let mut installed = BTreeSet::new();
        for &n in stmts {
            if let NodeKind::VarDecl { names, .. } = &self.ast.nodes[n].kind {
                for name in names {
                    if let Some(global) = self.ast.surface.borrowed_pools.get(name)
                        && let Some(cap) = self.ast.surface.pool_capabilities.get(global)
                    {
                        installed.insert(cap.clone());
                    }
                }
            }
        }
        if installed.is_empty() {
            return;
        }
        let Some(spec) = self.cur_real_frame().spec else {
            return;
        };
        let mut bindings = Vec::new();
        for v in self.vars.clone() {
            let name = self.ast.vardefs[v].name.clone();
            if self.ast.surface.borrowed_pools.contains_key(&name) {
                continue;
            }
            let Some(t) = self.ast.vardefs[v].ty else {
                continue;
            };
            let mut pools = BTreeSet::new();
            self.pools_in_type(t, &mut HashSet::new(), &mut pools);
            for pool in pools {
                let global = &self.ast.vardefs[pool].name;
                let Some(cap) = self.ast.surface.pool_capabilities.get(global).cloned() else {
                    continue;
                };
                if installed.contains(&cap) && !bindings.contains(&(v, cap.clone())) {
                    bindings.push((v, cap));
                }
            }
        }
        self.ast
            .surface
            .pool_installations
            .insert(b, crate::ast::surface::PoolInstallation { spec, bindings });
    }

    pub fn check_pool_destination(&mut self, ty: Option<TypeId>, depth: i32, _at: NodeId) {
        let Some(t) = ty else { return };
        if self.ast.surface.borrowed_pools.is_empty() {
            return;
        }
        let mut pools = BTreeSet::new();
        self.pools_in_type(t, &mut HashSet::new(), &mut pools);
        for pool in pools {
            let global = &self.ast.vardefs[pool].name;
            let Some((local, _)) = self
                .ast
                .surface
                .borrowed_pools
                .iter()
                .find(|(_, g)| *g == global)
            else {
                continue;
            };
            let Some(&binding) = self
                .vars
                .iter()
                .rev()
                .find(|&&v| self.ast.vardefs[v].name == *local)
            else {
                continue;
            };
            let region_depth = self.depth(Some(binding));
            if region_depth <= depth {
                continue;
            }
            self.error_line(self.ast.types[t].line, "a value whose type names a capability pool outlives its handler installation (§3.7)");
        }
    }

    pub fn check_pool_store(&mut self, ty: Option<TypeId>, at: NodeId) {
        if self.inreturn
            && let Some(f) = self.retframe
        {
            self.check_pool_destination(ty, self.frames[f].scopebase as i32, at);
        }
        if let Some(depth) = self
            .curdst
            .roots
            .alts
            .iter()
            .map(|a| self.depth(a.root))
            .min()
        {
            self.check_pool_destination(ty, depth, at);
        }
    }
}

/// Only binding liveness runs on a rejected tree: absent type/call facts do
/// not require instantiating types or running availability/borrow checking.
pub(super) fn roots(ast: &Ast) -> HashSet<NodeId> {
    let seeds = ast
        .surface
        .pool_installations
        .values()
        .filter(|p| !p.bindings.is_empty())
        .filter_map(|p| ast.fnspecs[p.spec].body)
        .collect();
    super::resource_liveness::caller_roots(ast, seeds)
}
pub(super) fn check_liveness(ast: &mut Ast) {
    let addresses = std::collections::HashMap::new();
    let roots = roots(ast);
    if roots.is_empty() {
        return;
    }
    let mut live = super::resource_liveness::Liveness::new(ast, &addresses);
    for body in roots {
        live.function(body);
    }
    let errors = live.pool_errors;
    for (at, message) in errors {
        if !ast.diagnostics.iter().any(|d| {
            d.file_idx == at.file_idx
                && d.line == at.line
                && d.col == at.col
                && d.message == message
        }) {
            ast.report(crate::diag::Diagnostic::new(
                at.file_idx,
                at.line,
                at.col,
                message,
            ));
        }
    }
    ast.diagnostics.sort_by_key(|d| (d.file_idx, d.line, d.col));
}
