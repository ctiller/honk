//! Possible active enum variants at owned places.
use super::*;

type Facts = HashMap<Vec<usize>, HashSet<usize>>;

impl Check<'_> {
    pub(super) fn variant_facts(&self, n: NodeId, s: &State) -> Facts {
        let node = &self.ast.nodes[n];
        let mut root = Facts::new();
        if let Some(variant) = node.variant {
            root.insert(Vec::new(), HashSet::from([variant]));
            if !matches!(node.kind, NodeKind::StructLit { .. }) {
                return root;
            }
        }
        match &node.kind {
            NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. } => {
                let Some((owner, path)) = super::super::resource_places::place(self.ast, n) else {
                    return Facts::new();
                };
                s.6.iter()
                    .filter(|((v, p), _)| owner == *v && p.starts_with(&path))
                    .map(|((_, p), variants)| (p[path.len()..].to_vec(), variants.clone()))
                    .collect()
            }
            NodeKind::StructLit { inits, .. } => {
                let mut facts = root;
                for (i, init) in inits.iter().enumerate() {
                    let Some(&field) = node.field_indices.get(i) else {
                        continue;
                    };
                    for (suffix, variants) in self.variant_facts(init.val, s) {
                        let mut path = vec![field];
                        path.extend(suffix);
                        facts.insert(path, variants);
                    }
                }
                facts
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                ..
            } => {
                let mut facts = root;
                for (index, &elem) in elems.iter().enumerate() {
                    for (suffix, variants) in self.variant_facts(elem, s) {
                        let mut path = vec![index];
                        path.extend(suffix);
                        facts.insert(path, variants);
                    }
                }
                if let (Some(value), Some(count)) = (fill_val, fill_count)
                    && matches!(self.ast.nodes[*count].kind, NodeKind::IntLit { val: 1, .. })
                {
                    for (suffix, variants) in self.variant_facts(*value, s) {
                        let mut path = vec![0];
                        path.extend(suffix);
                        facts.insert(path, variants);
                    }
                }
                facts
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                let Some(else_b) = else_b else {
                    return Facts::new();
                };
                let mut yes = self.variant_facts(*then_b, s);
                let no = self.variant_facts(*else_b, s);
                yes.retain(|path, variants| {
                    if let Some(other) = no.get(path) {
                        variants.extend(other);
                        true
                    } else {
                        false
                    }
                });
                yes
            }
            NodeKind::EarlyBlock(b) | NodeKind::InlineBlock { body: b, .. } => {
                self.variant_facts(*b, s)
            }
            _ => root,
        }
    }
}
