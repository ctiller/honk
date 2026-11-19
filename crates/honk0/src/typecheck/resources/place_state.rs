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
pub(super) struct PlaceState {
    absent: HashMap<FieldPath, bool>,
    lengths: HashMap<FieldPath, usize>,
    result_lengths: HashMap<Vec<usize>, usize>,
    call_lengths: HashMap<NodeId, HashMap<Vec<usize>, usize>>,
}

impl PlaceState {
    pub(super) fn array_indices(
        &self,
        owner: VarDefId,
        path: &[usize],
        size: usize,
        variants: &HashMap<FieldPath, HashSet<usize>>,
    ) -> Vec<usize> {
        self.array_indices_between(owner, path, 0, size, variants)
    }

    pub(super) fn array_indices_between(
        &self,
        owner: VarDefId,
        path: &[usize],
        start: usize,
        end: usize,
        variants: &HashMap<FieldPath, HashSet<usize>>,
    ) -> Vec<usize> {
        let mut explicit: HashSet<_> = self
            .absent
            .keys()
            .filter(|p| p.0 == owner && p.1.starts_with(path))
            .filter_map(|p| p.1.get(path.len()).copied())
            .filter(|&idx| start <= idx && idx < end)
            .collect();
        explicit.extend(
            variants
                .keys()
                .filter(|p| p.0 == owner && p.1.starts_with(path))
                .filter_map(|p| p.1.get(path.len()).copied())
                .filter(|&idx| start <= idx && idx < end),
        );
        explicit.extend(
            self.lengths
                .keys()
                .filter(|p| p.0 == owner && p.1.starts_with(path))
                .filter_map(|p| p.1.get(path.len()).copied())
                .filter(|&idx| start <= idx && idx < end),
        );
        let mut indices: Vec<_> = explicit.iter().copied().collect();
        // All other elements share the same inherited availability. Probe one.
        let mut default = start;
        while default < end && explicit.contains(&default) {
            default += 1;
        }
        if default < end {
            indices.push(default);
        }
        indices.sort_unstable();
        indices
    }

    pub(super) fn absent(&self, place: &FieldPath) -> bool {
        self.absent
            .iter()
            .filter(|(p, _)| p.0 == place.0 && place.1.starts_with(&p.1))
            .max_by_key(|(p, _)| p.1.len())
            .is_some_and(|(_, &absent)| absent)
    }

    pub(super) fn wholly_absent(&self, place: &FieldPath) -> bool {
        self.absent(place)
            && !self
                .absent
                .keys()
                .any(|p| p.0 == place.0 && p.1.starts_with(&place.1) && !self.absent(p))
    }

    pub(super) fn set(&mut self, place: FieldPath, absent: bool) {
        self.absent
            .retain(|p, _| p.0 != place.0 || !p.1.starts_with(&place.1));
        self.lengths
            .retain(|p, _| p.0 != place.0 || !p.1.starts_with(&place.1));
        if absent != self.absent(&place) {
            self.absent.insert(place, absent);
        }
    }

    pub(super) fn length(&self, owner: VarDefId, path: &[usize]) -> Option<usize> {
        self.lengths.get(&(owner, path.to_vec())).copied()
    }

    pub(super) fn source_lengths(
        &self,
        owner: VarDefId,
        path: &[usize],
    ) -> HashMap<Vec<usize>, usize> {
        self.lengths
            .iter()
            .filter(|((v, p), _)| *v == owner && p.starts_with(path))
            .map(|((_, p), &length)| (p[path.len()..].to_vec(), length))
            .collect()
    }

    pub(super) fn put_lengths(
        &mut self,
        owner: VarDefId,
        path: &[usize],
        facts: HashMap<Vec<usize>, usize>,
    ) {
        self.lengths
            .retain(|p, _| p.0 != owner || !p.1.starts_with(path));
        for (suffix, length) in facts {
            let mut full = path.to_vec();
            full.extend(suffix);
            self.lengths.insert((owner, full), length);
        }
    }

    pub(super) fn forget_length(&mut self, owner: VarDefId, path: &[usize]) {
        self.lengths.remove(&(owner, path.to_vec()));
    }

    pub(super) fn forget_owner_lengths(&mut self, owner: VarDefId) {
        self.lengths.retain(|p, _| p.0 != owner);
    }

    pub(super) fn set_length(&mut self, place: FieldPath, length: usize) {
        self.lengths.insert(place, length);
    }

    pub(super) fn call_lengths(&self, call: NodeId) -> HashMap<Vec<usize>, usize> {
        self.call_lengths.get(&call).cloned().unwrap_or_default()
    }

    pub(super) fn put_call_lengths(&mut self, call: NodeId, lengths: HashMap<Vec<usize>, usize>) {
        if lengths.is_empty() {
            self.call_lengths.remove(&call);
        } else {
            self.call_lengths.insert(call, lengths);
        }
    }

    pub(super) fn result_lengths(&self) -> HashMap<Vec<usize>, usize> {
        self.result_lengths.clone()
    }

    pub(super) fn put_result_lengths(&mut self, lengths: HashMap<Vec<usize>, usize>) {
        self.result_lengths = lengths;
    }

    pub(super) fn join(&mut self, other: &Self) {
        let mut paths: HashSet<_> = self
            .absent
            .keys()
            .chain(other.absent.keys())
            .cloned()
            .collect();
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
        merged.lengths = previous.lengths;
        merged
            .lengths
            .retain(|p, length| other.lengths.get(p) == Some(length));
        merged.result_lengths = previous.result_lengths;
        merged
            .result_lengths
            .retain(|p, length| other.result_lengths.get(p) == Some(length));
        merged.call_lengths = previous.call_lengths;
        merged.call_lengths.retain(|call, facts| {
            if let Some(other) = other.call_lengths.get(call) {
                facts.retain(|p, length| other.get(p) == Some(length));
            } else {
                facts.clear();
            }
            !facts.is_empty()
        });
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
            let follows = self.retarget == Some(n) && !s.2.contains(&v);
            if !self.collecting && !follows && (s.3.borrowed(v, &live) || s.2.contains(&v)) {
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
