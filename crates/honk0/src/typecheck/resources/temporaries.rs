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
}
