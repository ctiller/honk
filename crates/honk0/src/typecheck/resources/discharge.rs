//! Structural discharge obligations for owned fields at a scope exit.
use super::*;

impl Check<'_> {
    pub(super) fn needs_transfer_at(
        &self,
        t: TypeId,
        owner: VarDefId,
        path: &mut Vec<usize>,
        s: &State,
        seen: &mut HashSet<TypeId>,
    ) -> Option<String> {
        if s.7.wholly_absent(&(owner, path.clone())) || !seen.insert(t) {
            return None;
        }
        let result = match &self.ast.types[t].kind {
            TypeKind::Struct { st, inst, .. } => {
                let decl = &self.ast.structs[*st];
                if decl.is_tracked
                    && decl.discharge_req.is_none()
                    && !s.7.absent(&(owner, path.clone()))
                {
                    Some(decl.name.clone())
                } else {
                    inst.and_then(|i| {
                        self.ast.structinsts[i].ftypes.iter().enumerate().find_map(
                            |(idx, field)| {
                                path.push(idx);
                                let obligation = field.and_then(|field| {
                                    self.needs_transfer_at(field, owner, path, s, seen)
                                });
                                path.pop();
                                obligation
                            },
                        )
                    })
                }
            }
            TypeKind::Enum { en, inst, .. } => {
                let decl = &self.ast.enums[*en];
                let possible = s.6.get(&(owner, path.clone()));
                decl.variants.iter().enumerate().find_map(|(idx, variant)| {
                    if possible.is_some_and(|known| !known.contains(&idx)) {
                        return None;
                    }
                    if decl.is_tracked
                        && variant.discharge_req.is_none()
                        && !s.7.absent(&(owner, path.clone()))
                    {
                        return Some(decl.name.clone());
                    }
                    inst.and_then(|i| {
                        self.ast.enuminsts[i].vftypes[idx]
                            .iter()
                            .enumerate()
                            .find_map(|(field, ty)| {
                                path.push(field);
                                let obligation = ty.and_then(|ty| {
                                    self.needs_transfer_at(ty, owner, path, s, seen)
                                });
                                path.pop();
                                obligation
                            })
                    })
                })
            }
            TypeKind::Variant { adt, variant, .. } => {
                if let Some(variant) = variant {
                    let mut narrowed = s.clone();
                    narrowed
                        .6
                        .insert((owner, path.clone()), HashSet::from([*variant]));
                    self.needs_transfer_at(*adt, owner, path, &narrowed, seen)
                } else {
                    self.needs_transfer_at(*adt, owner, path, s, seen)
                }
            }
            TypeKind::Array {
                akind, sub, size, ..
            } => {
                let count = if *akind == ArrayKind::Fixed {
                    Some(*size as usize)
                } else {
                    s.7.length(owner, path)
                };
                // An unknown nonfixed length may contain a live owned element.
                // Visit sparse explicit facts and one inherited default element.
                s.7.array_indices(owner, path, count.unwrap_or(usize::MAX), &s.6)
                    .into_iter()
                    .find_map(|idx| {
                        path.push(idx);
                        let obligation = self.needs_transfer_at(*sub, owner, path, s, seen);
                        path.pop();
                        obligation
                    })
            }
            TypeKind::Refined { base, .. } => self.needs_transfer_at(*base, owner, path, s, seen),
            // A reference lends access to its target; it does not own the target's obligation.
            TypeKind::Ref { .. } => None,
            _ => None,
        };
        seen.remove(&t);
        result
    }

    pub(super) fn exit_scope(&mut self, out: &Exits, defs: &[VarDefId], at: NodeId) {
        if self.effects_only {
            return;
        }
        for &v in defs {
            let Some(t) = self.ast.vardefs[v].ty else {
                continue;
            };
            let name = [&out.next, &out.returns, &out.breaks, &out.continues]
                .into_iter()
                .flatten()
                .filter(|s| s.1.contains(&v))
                .find_map(|s| {
                    self.needs_transfer_at(t, v, &mut Vec::new(), s, &mut HashSet::new())
                });
            let Some(name) = name else {
                continue;
            };
            self.errors.push((
                self.ast
                    .surface
                    .decl_names_at
                    .get(&crate::clone::origin_of(self.ast, at))
                    .and_then(|names| {
                        self.ast.nodes[at]
                            .defs
                            .iter()
                            .position(|&d| d == v)
                            .and_then(|i| names.get(i))
                    })
                    .copied()
                    .unwrap_or(self.ast.vardefs[v].line),
                format!(
                    "tracked value {} of type {} is dropped without discharging its obligation",
                    self.ast.vardefs[v].name, name
                ),
            ));
        }
    }
}
