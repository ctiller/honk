//! Definite absence of owned resources at typed places.
use super::*;

pub(super) fn join(a: &mut Option<State>, b: Option<State>) {
    if let Some(b) = b {
        let first = a.is_none();
        let a = a.get_or_insert_with(State::default);
        a.0.extend(b.0);
        a.1.extend(b.1);
        a.2.extend(b.2);
        a.3.join(&b.3);
        a.4.extend(b.4);
        if first {
            a.6 = b.6;
            a.7 = b.7;
        } else {
            a.6.retain(|v, variants| {
                if let Some(other) = b.6.get(v) {
                    variants.extend(other);
                    true
                } else {
                    false
                }
            });
            a.7.join(&b.7);
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct PlaceState(HashMap<FieldPath, bool>);

impl PlaceState {
    pub(super) fn array_indices(
        &self,
        owner: VarDefId,
        path: &[usize],
        size: usize,
        variants: &HashMap<FieldPath, HashSet<usize>>,
    ) -> Vec<usize> {
        let mut explicit: HashSet<_> = self
            .0
            .keys()
            .filter(|p| p.0 == owner && p.1.starts_with(path))
            .filter_map(|p| p.1.get(path.len()).copied())
            .filter(|&idx| idx < size)
            .collect();
        explicit.extend(
            variants
                .keys()
                .filter(|p| p.0 == owner && p.1.starts_with(path))
                .filter_map(|p| p.1.get(path.len()).copied())
                .filter(|&idx| idx < size),
        );
        let mut indices: Vec<_> = explicit.iter().copied().collect();
        // All other elements share the same inherited availability. Probe one.
        let mut default = 0;
        while default < size && explicit.contains(&default) {
            default += 1;
        }
        if default < size {
            indices.push(default);
        }
        indices.sort_unstable();
        indices
    }

    pub(super) fn absent(&self, place: &FieldPath) -> bool {
        self.0
            .iter()
            .filter(|(p, _)| p.0 == place.0 && place.1.starts_with(&p.1))
            .max_by_key(|(p, _)| p.1.len())
            .is_some_and(|(_, &absent)| absent)
    }

    pub(super) fn wholly_absent(&self, place: &FieldPath) -> bool {
        self.absent(place)
            && !self
                .0
                .keys()
                .any(|p| p.0 == place.0 && p.1.starts_with(&place.1) && !self.absent(p))
    }

    pub(super) fn set(&mut self, place: FieldPath, absent: bool) {
        self.0
            .retain(|p, _| p.0 != place.0 || !p.1.starts_with(&place.1));
        self.0.insert(place, absent);
    }

    pub(super) fn join(&mut self, other: &Self) {
        let mut paths: HashSet<_> = self.0.keys().chain(other.0.keys()).cloned().collect();
        let previous = self.clone();
        let mut merged = Self::default();
        let mut paths: Vec<_> = paths.drain().collect();
        paths.sort_by_key(|p| p.1.len());
        for p in paths {
            let absent = previous.absent(&p) && other.absent(&p);
            if absent != merged.absent(&p) {
                merged.set(p, absent);
            }
        }
        *self = merged;
    }
}

impl Check<'_> {
    pub(super) fn mention(&mut self, n: NodeId, s: &mut State, moving: bool) {
        let Some(v) = self.binding(n) else {
            return;
        };
        if self.effects_only && !self.replay_owners.contains(&v) {
            return;
        }
        if s.0.contains(&v) || ((moving || !s.5) && s.4.iter().any(|p| p.0 == v)) {
            self.errors.push((
                self.ast.nodes[n].line,
                format!(
                    "tracked value {} is used after it was moved",
                    self.ast.vardefs[v].name
                ),
            ));
        }
        if moving {
            let live = self.live_after.get(&n).cloned().unwrap_or_default();
            if !self.collecting && (s.3.borrowed(v, &live) || s.2.contains(&v)) {
                self.errors.push((
                    self.ast.nodes[n].line,
                    format!(
                        "cannot move tracked value {} while borrowed",
                        self.ast.vardefs[v].name
                    ),
                ));
            }
            s.0.insert(v);
            s.4.retain(|p| p.0 != v);
            s.7.set((v, Vec::new()), true);
            s.1.remove(&v);
        }
    }
}
