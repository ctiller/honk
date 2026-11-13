//! Availability and ownership when evaluating a field projection.
use super::*;
impl Check<'_> {
    pub(super) fn project(&mut self, n: NodeId, obj: NodeId, s: State, moving: bool) -> Exits {
        let mut projected = s;
        let old = projected.5;
        projected.5 = true;
        let mut out = self.eval(obj, projected, false);
        for s in [
            &mut out.next,
            &mut out.returns,
            &mut out.breaks,
            &mut out.continues,
        ]
        .into_iter()
        .flatten()
        {
            s.5 = old;
        }
        if let Some(s) = &mut out.next
            && super::super::resource_places::place(self.ast, n).is_some()
            && self.ast.nodes[n].expr_type.is_some_and(|t| self.linear(t))
        {
            let source = super::super::resource_places::place(self.ast, n);
            let targets = s.3.address(self.ast, n);
            let borrowed_param = source.as_ref().is_some_and(|p| {
                let vd = &self.ast.vardefs[p.0];
                vd.is_param
                    && vd
                        .ty
                        .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            });
            if moving && (borrowed_param || targets.unknown || targets.places.len() != 1) {
                if !self.collecting {
                    let name = source
                        .as_ref()
                        .map_or("value", |p| self.ast.vardefs[p.0].name.as_str());
                    self.errors.push((
                        self.ast.nodes[obj].line,
                        format!("cannot move tracked value {name} without ownership"),
                    ));
                }
            } else {
                for place in targets.places {
                    if s.0.contains(&place.0)
                        || s.4.iter().any(|p| {
                            p.0 == place.0
                                && (place.1.starts_with(&p.1)
                                    || ((moving || !old) && p.1.starts_with(&place.1)))
                        })
                    {
                        self.errors.push((
                            self.ast.nodes[obj].line,
                            format!(
                                "tracked value {} is used after it was moved",
                                self.ast.vardefs[place.0].name
                            ),
                        ));
                    }
                    if moving {
                        let live = self.live_after.get(&n).cloned().unwrap_or_default();
                        if !self.collecting
                            && (s.3.borrowed_place(&place, &live) || s.2.contains(&place.0))
                        {
                            self.errors.push((
                                self.ast.nodes[obj].line,
                                format!(
                                    "cannot move tracked value {} while borrowed",
                                    self.ast.vardefs[place.0].name
                                ),
                            ));
                        }
                        s.7.set(place.clone(), true);
                        s.4.insert(place);
                    }
                }
            }
        }
        out
    }

    /// An element projection: its index is evaluated after the array.
    pub(super) fn index(
        &mut self,
        n: NodeId,
        obj: NodeId,
        idx: NodeId,
        s: State,
        moving: bool,
    ) -> Exits {
        let mut out = self.project(n, obj, s, moving);
        if let Some(s) = out.next.take() {
            out.merge(self.eval(idx, s, false));
        }
        out
    }
}
