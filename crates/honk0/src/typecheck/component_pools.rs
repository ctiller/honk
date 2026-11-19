use super::state::*;
use crate::ast::*;

impl<'a> TypeCheck<'a> {
    fn root_owner_pointee(&self, t: TypeId) -> Option<TypeId> {
        let TypeKind::Ref { sub, .. } = self.ast.types[t].kind else {
            return None;
        };
        let TypeKind::Struct { st, .. } = self.ast.types[sub].kind else {
            return None;
        };
        self.ast.structs[st].is_root.then_some(sub)
    }

    /// Facts about fields of one exact owner, in field/pool order. Owner type
    /// equality alone says nothing about the storage of its components.
    pub fn component_pools(&mut self, root: Option<VarDefId>, t: TypeId) -> Vec<ComponentPool> {
        let (Some(root), Some(owner_ty)) = (root, self.root_owner_pointee(t)) else {
            return Vec::new();
        };
        let si = self.get_struct_inst(owner_ty);
        let mut facts = Vec::new();
        for field in 0..self.ast.structinsts[si].ftypes.len() {
            let component = self.root_component(root, owner_ty, field as i32);
            for pool in self.pools_of(Some(component)) {
                facts.push(ComponentPool {
                    field: field as i32,
                    pool,
                });
            }
        }
        facts
    }

    pub fn seed_component_pools(&mut self, spec: FnSpecId, exactrefs: &[bool]) {
        for i in 0..self.ast.fnspecs[spec].roots.len() {
            let ra = self.ast.fnspecs[spec].roots[i].clone();
            if ra.cls <= 0 || !exactrefs.get(ra.cls as usize).copied().unwrap_or(false) {
                continue;
            }
            let t = self.ast.fnspecs[spec].arg_types[i];
            let Some(owner_ty) = self.root_owner_pointee(t) else {
                continue;
            };
            let p = self.ast.fnspecs[spec].params[i];
            let Some(root) = self.ref_root_of(p) else {
                continue;
            };
            for fact in ra.component_pools {
                let component = self.root_component(root, owner_ty, fact.field);
                let pools = &mut self.ast.vardefs[component].class_pools;
                if !pools.contains(&fact.pool) {
                    pools.push(fact.pool);
                    pools.sort_unstable();
                }
            }
        }
    }

    pub fn validate_component_pool_args(
        &mut self,
        spec: FnSpecId,
        argvals: &[Val],
        callnode: NodeId,
    ) {
        for (i, av) in argvals
            .iter()
            .enumerate()
            .take(self.ast.fnspecs[spec].roots.len())
        {
            let expected = self.ast.fnspecs[spec].roots[i].component_pools.clone();
            if expected.is_empty() || av.none() {
                continue;
            }
            let t = self.ast.fnspecs[spec].arg_types[i];
            let actual = if av.exact() {
                self.component_pools(av.root(&self.ast.vardefs), t)
            } else {
                Vec::new()
            };
            for fact in expected {
                if !actual.contains(&fact) {
                    let p = self.ast.fnspecs[spec].params[i];
                    let p_name = &self.ast.vardefs[p].name;
                    let pool_name = &self.ast.vardefs[fact.pool].name;
                    self.error(callnode, format!("recursive call passes {p_name} with a component rooted outside {pool_name}, which the cycle's entry call rooted there (§3.9)"));
                }
            }
        }
    }
}
