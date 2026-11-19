//! Values no binding owns: discarded temporaries, fills, and moves through references.
use super::*;

impl Check<'_> {
    /// A linear value nothing takes is dropped where `n` is (§9.8).
    pub(super) fn discard(&mut self, n: NodeId) {
        if self.effects_only || self.collecting {
            return;
        }
        if let Some(name) = self.dropped(n) {
            self.errors.push((
                self.ast.nodes[n].line,
                format!(
                    "a tracked value of type {name} is dropped without discharging its obligation"
                ),
            ));
        }
    }

    /// The type of an obligation the value of `n` holds, if it is not a place.
    fn dropped(&mut self, n: NodeId) -> Option<String> {
        match &self.ast.nodes[n].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                let (then_b, else_b) = (*then_b, *else_b);
                return self
                    .dropped(then_b)
                    .or_else(|| else_b.and_then(|b| self.dropped(b)));
            }
            NodeKind::Block { tail, .. } => return tail.and_then(|t| self.dropped(t)),
            NodeKind::MatchExpr { arms, .. } => {
                let bodies: Vec<_> = arms.iter().filter_map(|a| a.body).collect();
                return bodies.into_iter().find_map(|b| self.dropped(b));
            }
            // A builtin's result may be a place (`push` gives the new element);
            // the builtins that drop elements are judged by their array effects.
            NodeKind::Call { .. }
                if self.ast.nodes[n]
                    .call_info
                    .as_deref()
                    .is_none_or(|i| i.spec.is_none() && i.fv_body.is_none()) =>
            {
                return None;
            }
            NodeKind::ArrayLit {
                elems, fill_val, ..
            } if elems.is_empty() && fill_val.is_none() => return None,
            _ => {}
        }
        let t = self.ast.nodes[n].expr_type?;
        if super::super::resource_places::place(self.ast, n).is_some() || !self.linear(t) {
            return None;
        }
        let none = usize::MAX;
        self.needs_transfer_at(
            t,
            none,
            &mut Vec::new(),
            &State::default(),
            &mut HashSet::new(),
        )
    }

    /// A fill `[v; n]` of linear values repeats `v` unless `n` is 0 or 1;
    /// a count of 0 drops it.
    pub(super) fn linear_fill(&mut self, fill: NodeId, count: Option<NodeId>) -> bool {
        let Some(t) = self.ast.nodes[fill].expr_type else {
            return true;
        };
        if !self.linear(t) {
            return true;
        }
        let n = count.and_then(|c| match self.ast.nodes[c].kind {
            NodeKind::IntLit { val, .. } => Some(val),
            _ => None,
        });
        match n {
            Some(1) => true,
            Some(0) => {
                self.discard(fill);
                true
            }
            _ => {
                if !self.effects_only && !self.collecting {
                    let name = super::super::resource_places::place(self.ast, fill)
                        .map(|p| format!(" {}", self.ast.vardefs[p.0].name))
                        .unwrap_or_default();
                    self.errors.push((
                        self.ast.nodes[fill].line,
                        format!("cannot copy linear value{name}: a fill repeats it"),
                    ));
                }
                false
            }
        }
    }

    /// A reference lends access; moving its target needs ownership (§9.8).
    pub(super) fn move_through_ref(&mut self, n: NodeId) {
        if self.effects_only || self.collecting {
            return;
        }
        let Some(v) = self.ast.nodes[n].vdef else {
            return;
        };
        let Some(t) = self.ast.vardefs[v].ty else {
            return;
        };
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind
            && self.linear(sub)
        {
            self.errors.push((
                self.ast.nodes[n].line,
                format!(
                    "cannot move tracked value {} without ownership",
                    self.ast.vardefs[v].name
                ),
            ));
        }
    }

    /// An array literal moves its elements in, and a fill at most once.
    pub(super) fn array_literal(&mut self, n: NodeId, s: State) -> Exits {
        let NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            cap_expr,
        } = self.ast.nodes[n].kind.clone()
        else {
            return Exits::next(s);
        };
        let moving = self.ast.nodes[n]
            .expr_type
            .is_none_or(|t| match self.ast.types[t].kind {
                TypeKind::Array { sub, .. } => self.moves_to(Some(sub)),
                _ => true,
            });
        let fill = fill_val.map(|v| {
            let repeated = self.linear_fill(v, fill_count);
            let once = fill_count
                .is_some_and(|c| matches!(self.ast.nodes[c].kind, NodeKind::IntLit { val: 1, .. }));
            (v, moving && repeated && once)
        });
        self.sequence(
            elems
                .into_iter()
                .map(|v| (v, moving))
                .chain(fill)
                .chain(fill_count.into_iter().chain(cap_expr).map(|v| (v, false))),
            s,
        )
    }

    /// A `return` moves its values to by-value results.
    pub(super) fn ret(&mut self, vals: Vec<NodeId>, s: State) -> Exits {
        let track_ret = self
            .results
            .first()
            .copied()
            .is_some_and(|t| self.linear(t))
            || self.track_slots;
        let first = vals.first().copied().filter(|_| track_ret);
        let first_lengths = first.map(|v| self.length_facts(v, &s)).unwrap_or_default();
        let inputs = vals
            .into_iter()
            .enumerate()
            .map(|(i, v)| (v, self.moves_to(self.results.get(i).copied())))
            .collect::<Vec<_>>();
        let mut out = self.sequence(inputs, s);
        if let Some(s) = &mut out.next
            && let Some(v) = first
        {
            s.3.result = s.3.converted(self.ast, v, self.results.first().copied());
            s.7.put_result_lengths(if first_lengths.is_empty() {
                self.length_facts(v, s)
            } else {
                first_lengths
            });
        }
        join(&mut out.returns, out.next.take());
        out
    }
}
