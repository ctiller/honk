//! Availability and reference state at binding and assignment destinations.
use super::*;
impl Check<'_> {
    pub(super) fn declare(
        &mut self,
        n: NodeId,
        inits: Vec<NodeId>,
        by_ref: bool,
        s: State,
    ) -> Exits {
        let initializers = inits.clone();
        let any_linear = self.ast.nodes[n]
            .defs
            .iter()
            .any(|&v| self.ast.vardefs[v].ty.is_some_and(|t| self.linear(t)));
        let variants: Vec<_> = if any_linear {
            initializers
                .iter()
                .map(|&n| self.variant_facts(n, &s))
                .collect()
        } else {
            Vec::new()
        };
        let lengths: Vec<_> = if any_linear {
            initializers
                .iter()
                .map(|&n| self.length_facts(n, &s))
                .collect()
        } else {
            Vec::new()
        };
        let inputs = inits
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                let dest = self.ast.nodes[n]
                    .defs
                    .get(i)
                    .and_then(|&v| self.ast.vardefs[v].ty);
                (value, !by_ref && self.moves_to(dest))
            })
            .collect::<Vec<_>>();
        let mut out = self.sequence(inputs, s);
        if let Some(s) = &mut out.next {
            for (i, &v) in self.ast.nodes[n].defs.iter().enumerate() {
                if self.track_slots {
                    if let Some(&init) = initializers.get(i) {
                        s.3.bind(self.ast, v, init);
                    } else {
                        s.3.bind_unknown(self.ast, v);
                    }
                }
                if !self.ast.vardefs[v].ty.is_some_and(|t| self.linear(t)) {
                    continue;
                }
                s.0.remove(&v);
                s.4.retain(|p| p.0 != v);
                s.7.set((v, Vec::new()), false);
                if let Some(facts) = lengths.get(i) {
                    let facts = initializers
                        .get(i)
                        .filter(|&&init| matches!(self.ast.nodes[init].kind, NodeKind::Call { .. }))
                        .map(|&init| self.length_facts(init, s))
                        .unwrap_or_else(|| facts.clone());
                    s.7.put_lengths(v, &[], facts);
                }
                s.6.retain(|p, _| p.0 != v);
                if let Some(facts) = variants.get(i) {
                    for (path, variants) in facts {
                        s.6.insert((v, path.clone()), variants.clone());
                    }
                }
                s.1.insert(v);
            }
        }
        out
    }
    pub(super) fn assign(
        &mut self,
        op: crate::token::TType,
        lhs: NodeId,
        rhs: NodeId,
        s: State,
    ) -> Exits {
        let lt = self.ast.nodes[lhs].expr_type;
        let lhs_linear = lt.is_some_and(|t| self.linear(t));
        let variants = if lhs_linear {
            self.variant_facts(rhs, &s)
        } else {
            Default::default()
        };
        let lengths = if lhs_linear {
            self.length_facts(rhs, &s)
        } else {
            Default::default()
        };
        let moving = op != crate::token::TType::DotAssign;
        let mut out = self.eval(rhs, s, moving);
        if let Some(mut s) = out.next.take() {
            if self.track_slots
                && (op == crate::token::TType::DotAssign
                    || !lt.is_some_and(|t| self.ast.types[t].is_ref_or_slice()))
            {
                let at = s.3.address(self.ast, lhs);
                if self.collecting {
                    self.addresses.entry(lhs).or_default().join(&at);
                }
                let value = s.3.converted(self.ast, rhs, lt);
                s.3.store(&at, &value);
            }
            let assigned = super::super::resource_places::place(self.ast, lhs)
                .filter(|_| lt.is_some_and(|t| self.linear(t)));
            if let Some((v, path)) = assigned {
                if !self.collecting
                    && s.1.contains(&v)
                    && let Some(t) = lt
                    && let Some(name) =
                        self.needs_transfer_at(t, v, &mut path.clone(), &s, &mut HashSet::new())
                {
                    let mut start = lhs;
                    while let NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } =
                        self.ast.nodes[start].kind
                    {
                        start = obj;
                    }
                    self.errors.push((
                        self.ast.nodes[start].line,
                        format!(
                            "tracked value {} of type {} is dropped without discharging its obligation",
                            self.ast.vardefs[v].name, name
                        ),
                    ));
                }
                if path.is_empty() {
                    s.0.remove(&v);
                }
                s.4.retain(|p| p.0 != v || !p.1.starts_with(&path));
                s.7.set((v, path.clone()), false);
                let lengths = if matches!(self.ast.nodes[rhs].kind, NodeKind::Call { .. }) {
                    self.length_facts(rhs, &s)
                } else {
                    lengths
                };
                s.7.put_lengths(v, &path, lengths);
                s.6.retain(|p, _| p.0 != v || !p.1.starts_with(&path));
                for (suffix, possible) in variants {
                    let mut full = path.clone();
                    full.extend(suffix);
                    s.6.insert((v, full), possible);
                }
                s.1.insert(v);
                out.next = Some(s);
            } else {
                out.merge(self.eval(lhs, s, false));
            }
        }
        out
    }
}
