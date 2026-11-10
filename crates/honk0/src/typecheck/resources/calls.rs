//! Execution-order reference effects of typed calls and function values.
use super::*;
impl Check<'_> {
    pub(super) fn call_slots(
        &mut self,
        n: NodeId,
        spec: Option<FnSpecId>,
        args: &[NodeId],
        mut s: State,
    ) -> State {
        if !self.track_slots {
            return s;
        }
        let info = self.ast.nodes[n].call_info.as_deref();
        let (params, rets, body, key, relevant) = if let Some(spec) = spec {
            let f = &self.ast.fnspecs[spec];
            let relevant = f.env_reads.iter().any(|e| {
                self.ast.vardefs[e.var].ty.is_some_and(|t| {
                    !crate::typecheck::resource_slots::shape(self.ast, t).is_empty()
                        || crate::typecheck::resources::is_linear(self.ast, t)
                })
            }) || f.params.iter().any(|&v| {
                self.ast.vardefs[v].ty.is_some_and(|t| {
                    let t = match self.ast.types[t].kind {
                        TypeKind::Ref { sub, .. } => sub,
                        _ => t,
                    };
                    !crate::typecheck::resource_slots::shape(self.ast, t).is_empty()
                })
            }) || f
                .rets
                .iter()
                .any(|&t| !crate::typecheck::resource_slots::shape(self.ast, t).is_empty());
            (f.params.clone(), f.rets.clone(), f.body, spec, relevant)
        } else if let Some(body) = info.and_then(|i| i.fv_body) {
            (
                info.unwrap().fv_params.clone(),
                self.ast.nodes[n].expr_type.into_iter().collect(),
                Some(body),
                self.ast.fnspecs.len() + body,
                true,
            )
        } else {
            // Unresolved calls returning reference contents retain an unknown claim.
            if let Some(t) = self.ast.nodes[n].expr_type {
                s.3.values
                    .insert(n, crate::typecheck::resource_slots::shape(self.ast, t));
            }
            return s;
        };
        if !relevant {
            return s;
        }
        let result_ty = rets.first().copied();
        let old_values = s.3.values.clone();
        let old_result = std::mem::take(&mut s.3.result);
        let old_projecting = s.5;
        s.5 = false;
        let old_roots = s.3.known.clone();
        let owned = (s.0.clone(), s.1.clone(), s.2.clone());
        for (&v, &arg) in params.iter().zip(args) {
            s.3.bind(self.ast, v, arg);
        }
        let values = if let Some(body) = body.filter(|_| !self.calls.contains(&key)) {
            self.calls.insert(key);
            let old_effects = self.effects_only;
            let old_owners = self.replay_owners.clone();
            self.replay_owners.extend(s.0.iter().chain(&s.1));
            self.effects_only = true;
            let old_results = std::mem::replace(&mut self.results, rets);
            let mut out = self.eval(body, s, false);
            if let Some(normal) = &mut out.next {
                normal.3.result = normal.3.value(body);
            }
            let mut all = out.next.take();
            join(&mut all, out.returns.take());
            s = all.unwrap_or_default();
            let value = s.3.result.clone();
            self.results = old_results;
            self.effects_only = old_effects;
            self.replay_owners = old_owners;
            self.calls.remove(&key);
            value
        } else {
            // Missing or recursive retention effects are unknown, never empty.
            for t in s.3.refs.values_mut() {
                t.unknown = true;
            }
            result_ty
                .map(|t| crate::typecheck::resource_slots::shape(self.ast, t))
                .unwrap_or_default()
        };
        let domain: HashSet<_> = owned.0.iter().chain(&owned.1).copied().collect();
        s.0.retain(|v| domain.contains(v));
        s.1.retain(|v| domain.contains(v));
        s.4.retain(|p| domain.contains(&p.0));
        s.2 = owned.2;
        s.3.refs.retain(|p, _| old_roots.contains(&p.0));
        s.3.known = old_roots;
        s.3.values = old_values;
        s.3.values.insert(n, values);
        s.3.result = old_result;
        s.5 = old_projecting;
        s
    }
}
