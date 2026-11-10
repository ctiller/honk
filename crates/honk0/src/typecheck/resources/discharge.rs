//! Structural discharge obligations for owned fields at a scope exit.
use super::*;

impl Check<'_> {
    fn needs_transfer_at(
        &self,
        t: TypeId,
        owner: VarDefId,
        path: &mut Vec<usize>,
        moved: &HashSet<FieldPath>,
        seen: &mut HashSet<TypeId>,
    ) -> Option<String> {
        if moved.iter().any(|p| p.0 == owner && path.starts_with(&p.1)) || !seen.insert(t) {
            return None;
        }
        let result = match &self.ast.types[t].kind {
            TypeKind::Struct { st, inst, .. } => {
                let decl = &self.ast.structs[*st];
                if decl.is_tracked && decl.discharge_req.is_none() {
                    Some(decl.name.clone())
                } else {
                    inst.and_then(|i| {
                        self.ast.structinsts[i].ftypes.iter().enumerate().find_map(
                            |(idx, field)| {
                                path.push(idx);
                                let obligation = field.and_then(|field| {
                                    self.needs_transfer_at(field, owner, path, moved, seen)
                                });
                                path.pop();
                                obligation
                            },
                        )
                    })
                }
            }
            TypeKind::Enum { en, .. }
                if self.ast.enums[*en].is_tracked
                    && self.ast.enums[*en]
                        .variants
                        .iter()
                        .all(|v| v.discharge_req.is_none()) =>
            {
                Some(self.ast.enums[*en].name.clone())
            }
            TypeKind::Variant { adt, .. } => self.needs_transfer_at(*adt, owner, path, moved, seen),
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                sub,
                size,
                ..
            } => (0..*size).take(moved.len() + 1).find_map(|idx| {
                path.push(idx as usize);
                let obligation = self.needs_transfer_at(*sub, owner, path, moved, seen);
                path.pop();
                obligation
            }),
            TypeKind::Refined { base, .. } => {
                self.needs_transfer_at(*base, owner, path, moved, seen)
            }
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
                    self.needs_transfer_at(t, v, &mut Vec::new(), &s.4, &mut HashSet::new())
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
