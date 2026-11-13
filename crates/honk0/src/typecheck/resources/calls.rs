//! Execution-order reference effects of typed calls and function values.
use super::*;
impl Check<'_> {
    pub(super) fn call(
        &mut self,
        n: NodeId,
        callee: NodeId,
        args: Vec<NodeId>,
        s: State,
        moving: bool,
    ) -> Exits {
        let info = self.ast.nodes[n].call_info.as_deref();
        let push = info.is_some_and(|i| i.builtin == crate::builtins::BuiltinKind::Push as i32);
        if info.is_some_and(|i| i.builtin == crate::builtins::BuiltinKind::Copy as i32) {
            for &arg in &args {
                if let Some(v) = self.binding(arg) {
                    self.errors.push((
                        self.ast.nodes[arg].line,
                        format!("cannot copy linear value {}", self.ast.vardefs[v].name),
                    ));
                }
            }
        }
        let spec = info.and_then(|i| i.spec);
        let params = spec
            .map(|i| self.ast.fnspecs[i].params.clone())
            .or_else(|| {
                info.filter(|i| i.fv_body.is_some())
                    .map(|i| i.fv_params.clone())
            })
            .unwrap_or_default();
        let mut inputs = Vec::new();
        if let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind {
            inputs.push(obj);
        }
        inputs.extend(args.iter().copied());
        let arg_nodes = inputs.clone();
        let inputs = inputs
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let lend = params
                    .get(i)
                    .and_then(|&v| self.ast.vardefs[v].ty)
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
                (n, (spec.is_some() && !lend) || (push && i == 1))
            })
            .collect::<Vec<_>>();
        let inherited = s.2.clone();
        let mut out = Exits::next(s);
        let mut written = HashSet::new();
        for (arg, moving) in inputs {
            if spec.is_some()
                && let Some(s) = &out.next
            {
                self.written_through(arg, &arg_nodes, &params, s, &mut written);
            }
            if let Some(s) = out.next.take() {
                out.merge(self.eval(arg, s, moving));
                // A temporary lent to a reference parameter ends with the call.
                if spec.is_some() && !moving && out.next.is_some() {
                    self.discard(arg);
                }
            }
            if self.track_slots
                && let Some(s) = &mut out.next
            {
                let idx = arg_nodes.iter().position(|&a| a == arg).unwrap_or(0);
                let dest = params.get(idx).and_then(|&v| self.ast.vardefs[v].ty);
                let value = s.3.converted(self.ast, arg, dest);
                for &owner in &s.1 {
                    if self.ast.vardefs[owner].ty.is_some_and(|t| self.linear(t))
                        && s.3.loans(&value, owner)
                    {
                        s.2.insert(owner);
                    }
                }
            }
        }
        if let Some(mut s) = out.next.take() {
            for owner in written {
                s.7.forget_owner_lengths(owner);
            }
            self.array_call_effect(n, callee, &args, moving, &mut s);
            out.next = Some(self.call_slots(n, spec, &arg_nodes, s));
        }
        for s in [
            &mut out.next,
            &mut out.returns,
            &mut out.breaks,
            &mut out.continues,
        ]
        .into_iter()
        .flatten()
        {
            s.2 = inherited.clone();
        }
        out
    }
    /// The owners whose arrays a call may resize through the writable
    /// reference parameter `arg` is lent to.
    fn written_through(
        &mut self,
        arg: NodeId,
        args: &[NodeId],
        params: &[VarDefId],
        s: &State,
        written: &mut HashSet<VarDefId>,
    ) {
        let idx = args.iter().position(|&a| a == arg).unwrap_or(0);
        let Some(dest) = params.get(idx).and_then(|&v| self.ast.vardefs[v].ty) else {
            return;
        };
        let TypeKind::Ref { sub, .. } = self.ast.types[dest].kind else {
            return;
        };
        if self.ast.types[dest].cq || self.ast.types[sub].cq {
            return;
        }
        if let Some((v, _)) = super::super::resource_places::place(self.ast, arg) {
            written.insert(v);
        }
        if self.track_slots {
            let value = s.3.converted(self.ast, arg, Some(dest));
            for &owner in &s.1 {
                if self.ast.vardefs[owner].ty.is_some_and(|t| self.linear(t))
                    && s.3.loans(&value, owner)
                {
                    written.insert(owner);
                }
            }
        }
    }
    pub(super) fn call_slots(
        &mut self,
        n: NodeId,
        spec: Option<FnSpecId>,
        args: &[NodeId],
        mut s: State,
    ) -> State {
        if !self.track_slots && !self.ast.nodes[n].expr_type.is_some_and(|t| self.linear(t)) {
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
            }) || f.rets.iter().any(|&t| {
                !crate::typecheck::resource_slots::shape(self.ast, t).is_empty()
                    || crate::typecheck::resources::is_linear(self.ast, t)
            });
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
        let old_result_lengths = s.7.result_lengths();
        s.7.put_result_lengths(HashMap::new());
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
        let result_lengths = s.7.result_lengths();
        s.7.put_result_lengths(old_result_lengths);
        s.7.put_call_lengths(n, result_lengths);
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
