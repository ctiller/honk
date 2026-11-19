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
        let spec = self.cur_real_frame().spec;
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

    fn pool_binding(&self, pool: VarDefId) -> Option<VarDefId> {
        let global = &self.ast.vardefs[pool].name;
        let (local, _) = self
            .ast
            .surface
            .borrowed_pools
            .iter()
            .find(|(_, g)| *g == global)?;
        self.vars
            .iter()
            .rev()
            .copied()
            .find(|&v| self.ast.vardefs[v].name == *local)
    }

    fn pool_escape(&mut self, pool: VarDefId, mut at: NodeId) -> ! {
        let global = &self.ast.vardefs[pool].name;
        let cap = &self.ast.surface.pool_capabilities[global];
        let message = format!(
            "a value naming {cap}'s pool outlives the with that handles {cap} (effects §3.7)"
        );
        while let NodeKind::Block {
            tail: Some(tail), ..
        } = self.ast.nodes[at].kind
        {
            at = tail;
        }
        if let NodeKind::AsCast { ty, .. } = self.ast.nodes[at].kind {
            self.error_line(self.ast.types[ty].line, message);
        }
        self.error(at, message);
    }

    /// Failed conversion between installations of the same capability: the
    /// source's inner pool cannot become the destination's outer pool.
    pub fn check_pool_transfer(&mut self, source: Option<TypeId>, dest: TypeId, at: NodeId) {
        let Some(source) = source else { return };
        if self.ast.surface.borrowed_pools.is_empty() || source == dest {
            return;
        }
        let mut sources = BTreeSet::new();
        let mut destinations = BTreeSet::new();
        self.pools_in_type(source, &mut HashSet::new(), &mut sources);
        self.pools_in_type(dest, &mut HashSet::new(), &mut destinations);
        for pool in sources {
            let Some(binding) = self.pool_binding(pool) else {
                continue;
            };
            let cap = self
                .ast
                .surface
                .pool_capabilities
                .get(&self.ast.vardefs[pool].name);
            if cap.is_none() {
                continue;
            }
            let escapes = destinations.iter().any(|&other| {
                other != pool
                    && cap
                        == self
                            .ast
                            .surface
                            .pool_capabilities
                            .get(&self.ast.vardefs[other].name)
                    && self
                        .pool_binding(other)
                        .is_some_and(|outer| self.depth(Some(binding)) > self.depth(Some(outer)))
            });
            if escapes {
                self.pool_escape(pool, at);
            }
        }
    }

    pub fn check_pool_destination(&mut self, ty: Option<TypeId>, depth: i32, at: NodeId) {
        let Some(t) = ty else { return };
        if self.ast.surface.borrowed_pools.is_empty() {
            return;
        }
        let mut pools = BTreeSet::new();
        self.pools_in_type(t, &mut HashSet::new(), &mut pools);
        for pool in pools {
            let Some(binding) = self.pool_binding(pool) else {
                continue;
            };
            let region_depth = self.depth(Some(binding));
            if region_depth <= depth {
                continue;
            }
            self.pool_escape(pool, at);
        }
    }

    pub fn check_pool_store(&mut self, ty: Option<TypeId>, at: NodeId) {
        let at = self.curdst.site.unwrap_or(at);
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
/// An installation in a global initializer is judged over the
/// initializers (language §11.1).
pub(super) fn roots(ast: &Ast) -> HashSet<NodeId> {
    let mut seeds = HashSet::new();
    for p in ast.surface.pool_installations.values() {
        if p.bindings.is_empty() {
            continue;
        }
        match p.spec {
            Some(spec) => seeds.extend(ast.fnspecs[spec].body),
            None => seeds.extend(ast.globals.iter().copied()),
        }
    }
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
