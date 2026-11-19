//! Exact array lengths retained only when every reaching path agrees.
use super::*;

impl Check<'_> {
    pub(super) fn array_call_effect(
        &mut self,
        call: NodeId,
        callee: NodeId,
        args: &[NodeId],
        moving: bool,
        s: &mut State,
    ) {
        use crate::builtins::BuiltinKind;
        let Some(info) = self.ast.nodes[call].call_info.as_deref() else {
            return;
        };
        let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind else {
            return;
        };
        let Some((owner, path)) = super::super::resource_places::place(self.ast, obj) else {
            return;
        };
        let Some(array_ty) = self.ast.nodes[obj].expr_type else {
            return;
        };
        let TypeKind::Array { sub, .. } = self.ast.types[array_ty].kind else {
            return;
        };
        let owned_elements = self.linear(sub);
        if !owned_elements {
            return;
        }
        let root = (owner, path.clone());
        let old = s.7.length(owner, &path);
        let count = args
            .first()
            .and_then(|&arg| match self.ast.nodes[arg].kind {
                NodeKind::IntLit { val, .. } if val >= 0 => Some(val as usize),
                _ => None,
            });
        let kind = info.builtin;
        if kind == BuiltinKind::Resize as i32
            && args.len() > 1
            && self.linear(sub)
            && !matches!((old, count), (Some(before), Some(after)) if after <= before)
            && !self.collecting
        {
            self.errors.push((
                self.ast.nodes[args[1]].line,
                format!("cannot copy linear value {}", self.ast.vardefs[owner].name),
            ));
        }
        if kind == BuiltinKind::Append as i32
            && let Some(&source) = args.first()
            && !matches!(self.ast.nodes[source].kind, NodeKind::ArrayLit { .. })
            && self.linear(sub)
            && self.length_facts(source, s).get(&Vec::new()) != Some(&0)
            && !self.collecting
        {
            self.errors.push((
                self.ast.nodes[source].line,
                format!("cannot copy linear value {}", self.ast.vardefs[owner].name),
            ));
        }
        let drop_range = match kind {
            k if k == BuiltinKind::Clear as i32 => Some((Some(0), old)),
            k if k == BuiltinKind::PopN as i32 => {
                Some((old.and_then(|n| count.and_then(|c| n.checked_sub(c))), old))
            }
            k if k == BuiltinKind::Resize as i32 => {
                if let (Some(before), Some(after)) = (old, count) {
                    if after < before {
                        Some((Some(after), old))
                    } else {
                        None
                    }
                } else {
                    Some((None, old))
                }
            }
            k if k == BuiltinKind::Pop as i32 && !moving => {
                Some((old.and_then(|n| n.checked_sub(1)), old))
            }
            _ => None,
        };
        if owned_elements && let Some((start, end)) = drop_range {
            let obligation = if let (Some(start), Some(end)) = (start, end) {
                s.7.array_indices_between(owner, &path, start, end, &s.6)
                    .into_iter()
                    .find_map(|idx| {
                        let mut child = path.clone();
                        child.push(idx);
                        self.needs_transfer_at(sub, owner, &mut child, s, &mut HashSet::new())
                    })
            } else {
                self.needs_transfer_at(array_ty, owner, &mut path.clone(), s, &mut HashSet::new())
            };
            if let Some(name) = obligation
                && !self.collecting
            {
                self.errors.push((
                    self.ast.nodes[obj].line,
                    format!(
                        "tracked value {} of type {} is dropped without discharging its obligation",
                        self.ast.vardefs[owner].name, name
                    ),
                ));
            }
        }
        let next = match kind {
            k if k == BuiltinKind::Push as i32 => old.and_then(|n| n.checked_add(1)),
            k if k == BuiltinKind::Append as i32 => old.and_then(|n| {
                args.first()
                    .and_then(|&arg| self.length_facts(arg, s).get(&Vec::new()).copied())
                    .and_then(|extra| n.checked_add(extra))
            }),
            k if k == BuiltinKind::Pop as i32 => old.and_then(|n| n.checked_sub(1)),
            k if k == BuiltinKind::PopN as i32 => {
                old.and_then(|n| count.and_then(|c| n.checked_sub(c)))
            }
            k if k == BuiltinKind::Clear as i32 => Some(0),
            k if k == BuiltinKind::Resize as i32 => count,
            _ => return,
        };
        if kind == BuiltinKind::Clear as i32 {
            s.7.set(root.clone(), false);
            s.6.retain(|(v, p), _| *v != owner || !p.starts_with(&path));
        } else if owned_elements && kind == BuiltinKind::Push as i32 {
            if let Some(index) = old {
                let mut child = path.clone();
                child.push(index);
                s.4.retain(|(v, p)| *v != owner || !p.starts_with(&child));
                s.7.set((owner, child.clone()), false);
                s.6.retain(|(v, p), _| *v != owner || !p.starts_with(&child));
            } else {
                s.7.set(root.clone(), false);
            }
        }
        s.7.forget_length(owner, &path);
        if let Some(next) = next {
            s.7.set_length(root, next);
        }
    }
    pub(super) fn length_facts(&self, n: NodeId, s: &State) -> HashMap<Vec<usize>, usize> {
        let node = &self.ast.nodes[n];
        match &node.kind {
            NodeKind::Call { .. } => s.7.call_lengths(n),
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. } => {
                let Some((owner, path)) = super::super::resource_places::place(self.ast, n) else {
                    return HashMap::new();
                };
                s.7.source_lengths(owner, &path)
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                ..
            } => {
                let mut facts = HashMap::new();
                let count = if fill_val.is_none() {
                    Some(elems.len())
                } else {
                    fill_count.and_then(|n| match self.ast.nodes[n].kind {
                        NodeKind::IntLit { val, .. } if val >= 0 => Some(val as usize),
                        _ => None,
                    })
                };
                if let Some(count) = count {
                    facts.insert(Vec::new(), count);
                }
                for (index, &elem) in elems.iter().enumerate() {
                    for (suffix, length) in self.length_facts(elem, s) {
                        let mut path = vec![index];
                        path.extend(suffix);
                        facts.insert(path, length);
                    }
                }
                facts
            }
            NodeKind::StructLit { inits, .. } => {
                let mut facts = HashMap::new();
                for (i, init) in inits.iter().enumerate() {
                    let Some(&field) = node.field_indices.get(i) else {
                        continue;
                    };
                    for (suffix, length) in self.length_facts(init.val, s) {
                        let mut path = vec![field];
                        path.extend(suffix);
                        facts.insert(path, length);
                    }
                }
                facts
            }
            // Effectful expressions need a value snapshot at their execution point.
            // A source-AST reread here could preserve a stale length.
            _ => HashMap::new(),
        }
    }
}
