//! Availability of linear bindings over the typed execution graph.
use crate::ast::*;
use crate::diag::{Diagnostic, Line};
use std::collections::{HashMap, HashSet};
mod calls;
mod discharge;
mod place_state;
mod variant_facts;
#[derive(Clone, Default)]
struct State(
    HashSet<VarDefId>,
    HashSet<VarDefId>,
    HashSet<VarDefId>,
    super::resource_slots::Slots,
    HashSet<FieldPath>,
    bool,
    HashMap<FieldPath, HashSet<usize>>,
    place_state::PlaceState,
);
#[derive(Default)]
struct Exits {
    next: Option<State>,
    returns: Option<State>,
    breaks: Option<State>,
    continues: Option<State>,
}

use place_state::join;

impl Exits {
    fn next(s: State) -> Self {
        Self {
            next: Some(s),
            ..Self::default()
        }
    }
    fn merge(&mut self, other: Self) {
        join(&mut self.next, other.next);
        join(&mut self.returns, other.returns);
        join(&mut self.breaks, other.breaks);
        join(&mut self.continues, other.continues);
    }
}

struct Check<'a> {
    ast: &'a Ast,
    linear: HashMap<TypeId, bool>,
    errors: Vec<(Line, String)>,
    results: Vec<TypeId>,
    live_after: HashMap<NodeId, HashSet<FieldPath>>,
    calls: HashSet<FnSpecId>,
    effects_only: bool,
    replay_owners: HashSet<VarDefId>,
    track_slots: bool,
    collecting: bool,
    addresses: HashMap<NodeId, super::resource_slots::Targets>,
}

impl Check<'_> {
    fn linear(&mut self, t: TypeId) -> bool {
        if let Some(&v) = self.linear.get(&t) {
            return v;
        }
        self.linear.insert(t, false);
        let ty = &self.ast.types[t];
        let v = ty.tracked
            || match &ty.kind {
                TypeKind::Struct { st, inst, .. } => {
                    self.ast.structs[*st].is_tracked
                        || inst.is_some_and(|i| {
                            self.ast.structinsts[i]
                                .ftypes
                                .clone()
                                .into_iter()
                                .flatten()
                                .any(|t| self.linear(t))
                        })
                }
                TypeKind::Enum { en, inst, .. } => {
                    self.ast.enums[*en].is_tracked
                        || inst.is_some_and(|i| {
                            self.ast.enuminsts[i]
                                .vftypes
                                .clone()
                                .into_iter()
                                .flatten()
                                .flatten()
                                .any(|t| self.linear(t))
                        })
                }
                TypeKind::Variant { adt, .. } => self.linear(*adt),
                TypeKind::Array { sub, .. } => self.linear(*sub),
                TypeKind::Ref { .. } => ty.excl,
                _ => false,
            };
        self.linear.insert(t, v);
        v
    }

    fn moves_to(&self, t: Option<TypeId>) -> bool {
        !t.is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
    }

    fn field_type(&self, n: NodeId, i: usize) -> Option<TypeId> {
        let node = &self.ast.nodes[n];
        let idx = *node.field_indices.get(i)?;
        if let Some(s) = node.sinst {
            return self.ast.structinsts[s].ftypes[idx];
        }
        if let (Some(e), Some(v)) = (node.einst, node.variant) {
            return self.ast.enuminsts[e].vftypes[v][idx];
        }
        None
    }

    fn binding(&mut self, n: NodeId) -> Option<VarDefId> {
        let v = self.ast.nodes[n].vdef?;
        self.ast.vardefs[v]
            .ty
            .filter(|&t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) && self.linear(t))
            .map(|_| v)
    }

    fn sequence(&mut self, nodes: impl IntoIterator<Item = (NodeId, bool)>, s: State) -> Exits {
        let mut out = Exits::next(s);
        for (n, moving) in nodes {
            let Some(s) = out.next.take() else {
                break;
            };
            out.merge(self.eval(n, s, moving));
        }
        out
    }

    fn deferred(&mut self, out: Exits, defers: &[NodeId]) -> Exits {
        let mut result = Exits::default();
        for (kind, s) in [out.next, out.returns, out.breaks, out.continues]
            .into_iter()
            .enumerate()
        {
            let Some(s) = s else {
                continue;
            };
            let mut actions = self.sequence(defers.iter().rev().map(|&n| (n, false)), s);
            if let Some(s) = actions.next.take() {
                let dest = match kind {
                    0 => &mut result.next,
                    1 => &mut result.returns,
                    2 => &mut result.breaks,
                    _ => &mut result.continues,
                };
                join(dest, Some(s));
            }
            result.merge(actions);
        }
        result
    }

    fn block(&mut self, stmts: &[NodeId], tail: Option<NodeId>, s: State, moving: bool) -> Exits {
        let mut out = Exits::next(s);
        let mut defers = Vec::new();
        let mut escaped = Exits::default();
        for &n in stmts {
            let Some(s) = out.next.take() else {
                break;
            };
            if let NodeKind::Defer(body) = self.ast.nodes[n].kind {
                defers.push(body);
                out.next = Some(s);
            } else {
                let mut step = self.eval(n, s, false);
                let normal = step.next.take();
                escaped.merge(self.deferred(step, &defers));
                out.next = normal;
            }
        }
        if let Some(t) = tail
            && let Some(s) = out.next.take()
        {
            out.merge(self.eval(t, s, moving));
        }
        escaped.merge(self.deferred(out, &defers));
        for &n in stmts {
            self.exit_scope(&escaped, &self.ast.nodes[n].defs, n);
        }
        escaped
    }

    fn looping(&mut self, cond: Option<NodeId>, body: NodeId, s: State, may_skip: bool) -> Exits {
        let mut entry = s.clone();
        let mut out = Exits::default();
        loop {
            let mut tested = if let Some(c) = cond {
                self.eval(c, entry.clone(), false)
            } else {
                Exits::next(entry.clone())
            };
            let Some(start) = tested.next.take() else {
                out.merge(tested);
                break;
            };
            out.merge(tested);
            if may_skip {
                join(&mut out.next, Some(start.clone()));
            }
            let mut step = self.eval(body, start, false);
            join(&mut out.next, step.breaks.take());
            let mut back = step.next.take();
            join(&mut back, step.continues.take());
            out.merge(step);
            let before = (
                entry.0.clone(),
                entry.3.clone(),
                entry.4.clone(),
                entry.6.clone(),
                entry.7.clone(),
            );
            if let Some(back) = back {
                entry.0.extend(back.0);
                entry.1.extend(back.1);
                entry.3.join(&back.3);
                entry.4.extend(back.4);
                entry.6.retain(|place, variants| {
                    if let Some(other) = back.6.get(place) {
                        variants.extend(other);
                        true
                    } else {
                        false
                    }
                });
                entry.7.join(&back.7);
            } else {
                break;
            }
            if entry.0 == before.0
                && entry.3 == before.1
                && entry.4 == before.2
                && entry.6 == before.3
                && entry.7 == before.4
            {
                break;
            }
        }
        out
    }

    fn eval(&mut self, n: NodeId, s: State, moving: bool) -> Exits {
        let mut out = self.eval_inner(n, s, moving);
        if self.track_slots
            && let Some(s) = &mut out.next
        {
            if self.collecting
                && matches!(
                    self.ast.nodes[n].kind,
                    NodeKind::Dot { .. } | NodeKind::Index { .. }
                )
            {
                self.addresses
                    .entry(n)
                    .or_default()
                    .join(&s.3.address(self.ast, n));
            }
            s.3.finish(self.ast, n);
        }
        out
    }

    fn eval_inner(&mut self, n: NodeId, mut s: State, moving: bool) -> Exits {
        match self.ast.nodes[n].kind.clone() {
            NodeKind::Ident { .. } => {
                self.mention(n, &mut s, moving);
                Exits::next(s)
            }
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => Exits::next(s),
            NodeKind::Block { stmts, tail, .. } => self.block(&stmts, tail, s, moving),
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                let mut out = self.eval(cond, s, false);
                if let Some(s) = out.next.take() {
                    out.merge(self.eval(then_b, s.clone(), moving));
                    out.merge(else_b.map_or_else(
                        || Exits::next(s.clone()),
                        |b| self.eval(b, s.clone(), moving),
                    ));
                }
                out
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let mut out = self.eval(scrutinee, s, false);
                if let Some(s) = out.next.take() {
                    for arm in arms {
                        if let Some(b) = arm.body {
                            out.merge(self.eval(b, s.clone(), moving));
                        }
                    }
                }
                out
            }
            NodeKind::While { cond, body } => self.looping(Some(cond), body, s, true),
            NodeKind::LoopExpr { body } => self.looping(None, body, s, false),
            NodeKind::ForLoop { iter, body, .. } => {
                let mut out = self.eval(iter, s, false);
                if let Some(s) = out.next.take() {
                    out.merge(self.looping(None, body, s, true));
                }
                out
            }
            NodeKind::VarDecl { inits, by_ref, .. } => {
                let initializers = inits.clone();
                let variants: Vec<_> = initializers
                    .iter()
                    .map(|&n| self.variant_facts(n, &s))
                    .collect();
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
                        s.0.remove(&v);
                        s.4.retain(|p| p.0 != v);
                        s.7.set((v, Vec::new()), false);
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
            NodeKind::Return { vals, .. } => {
                let first = vals.first().copied();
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
                }
                join(&mut out.returns, out.next.take());
                out
            }
            NodeKind::Break(v) => {
                let mut out = self.sequence(v.into_iter().map(|v| (v, moving)), s);
                join(&mut out.breaks, out.next.take());
                out
            }
            NodeKind::Continue => Exits {
                continues: Some(s),
                ..Exits::default()
            },
            NodeKind::Call { callee, args, .. } => {
                let info = self.ast.nodes[n].call_info.as_deref();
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
                inputs.extend(args);
                let arg_nodes = inputs.clone();
                let inputs = inputs
                    .into_iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let lend = params
                            .get(i)
                            .and_then(|&v| self.ast.vardefs[v].ty)
                            .is_some_and(|t| {
                                matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                            });
                        (n, spec.is_some() && !lend)
                    })
                    .collect::<Vec<_>>();
                let inherited = s.2.clone();
                let mut out = Exits::next(s);
                for (arg, moving) in inputs {
                    if let Some(s) = out.next.take() {
                        out.merge(self.eval(arg, s, moving));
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
                if let Some(s) = out.next.take() {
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
            NodeKind::Assign { op, lhs, rhs } => {
                let variants = self.variant_facts(rhs, &s);
                let mut out = self.eval(rhs, s, true);
                if let Some(mut s) = out.next.take() {
                    let lt = self.ast.nodes[lhs].expr_type;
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
                    let assigned = super::resource_places::place(self.ast, lhs)
                        .filter(|_| lt.is_some_and(|t| self.linear(t)));
                    if let Some((v, path)) = assigned {
                        if !self.collecting
                            && s.1.contains(&v)
                            && let Some(t) = lt
                            && let Some(name) = self.needs_transfer_at(
                                t,
                                v,
                                &mut path.clone(),
                                &s,
                                &mut HashSet::new(),
                            )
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
            NodeKind::StructLit { inits, .. } => {
                let inputs = inits
                    .into_iter()
                    .enumerate()
                    .map(|(i, f)| (f.val, self.moves_to(self.field_type(n, i))))
                    .collect::<Vec<_>>();
                self.sequence(inputs, s)
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => {
                let moving =
                    self.ast.nodes[n]
                        .expr_type
                        .is_none_or(|t| match self.ast.types[t].kind {
                            TypeKind::Array { sub, .. } => self.moves_to(Some(sub)),
                            _ => true,
                        });
                self.sequence(
                    elems
                        .into_iter()
                        .chain(fill_val)
                        .map(|v| (v, moving))
                        .chain(fill_count.into_iter().chain(cap_expr).map(|v| (v, false))),
                    s,
                )
            }
            NodeKind::Dot { obj, .. } => {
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
                    && super::resource_places::place(self.ast, n).is_some()
                    && self.ast.nodes[n].expr_type.is_some_and(|t| self.linear(t))
                {
                    let source = super::resource_places::place(self.ast, n);
                    let targets = s.3.address(self.ast, n);
                    let borrowed_param = source.as_ref().is_some_and(|p| {
                        let vd = &self.ast.vardefs[p.0];
                        vd.is_param
                            && vd.ty.is_some_and(|t| {
                                matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                            })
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
            NodeKind::Unary { expr, .. } => self.eval(expr, s, false),
            NodeKind::WithExpr {
                handler_args, body, ..
            } => {
                let mut out = self.sequence(handler_args.into_iter().map(|a| (a, false)), s);
                if let Some(s) = out.next.take() {
                    out.merge(self.eval(body, s, moving));
                }
                out
            }
            NodeKind::EarlyBlock(b) | NodeKind::InlineBlock { body: b, .. } => {
                self.eval(b, s, moving)
            }
            _ => {
                let mut nodes = Vec::new();
                crate::clone::children(self.ast, n, |c| nodes.push((c, false)));
                self.sequence(nodes, s)
            }
        }
    }
}

pub(super) fn is_linear(ast: &Ast, t: TypeId) -> bool {
    Check {
        ast,
        linear: HashMap::new(),
        errors: Vec::new(),
        results: Vec::new(),
        live_after: HashMap::new(),
        calls: HashSet::new(),
        effects_only: false,
        replay_owners: HashSet::new(),
        track_slots: false,
        collecting: false,
        addresses: HashMap::new(),
    }
    .linear(t)
}

pub fn check(ast: &mut Ast) {
    if !ast.diagnostics.is_empty() {
        return;
    }
    let mut checker = Check {
        ast,
        linear: HashMap::new(),
        errors: Vec::new(),
        results: Vec::new(),
        live_after: HashMap::new(),
        calls: HashSet::new(),
        effects_only: false,
        replay_owners: HashSet::new(),
        track_slots: false,
        collecting: false,
        addresses: HashMap::new(),
    };
    checker.collecting = true;
    for spec in ast.fnspecs.iter() {
        // Program run/abandon bodies implement primitive handle discharge.
        let f = &ast.functions[spec.sf];
        if ast.surface.synthetic_file == Some(f.line.file_idx) {
            continue;
        }

        checker.track_slots = ast.surface.resource_borrow_functions.contains(&spec.id);
        checker.results = spec.rets.clone();
        if let Some(body) = spec.body {
            let mut s = State::default();
            s.1.extend(spec.params.iter().copied());
            let out = checker.eval(body, s, checker.moves_to(spec.rets.first().copied()));
            checker.exit_scope(&out, &spec.params, body);
        }
    }
    checker.collecting = false;
    checker.errors.clear();
    let mut liveness = super::resource_liveness::Liveness::new(ast, &checker.addresses);
    for spec in ast.fnspecs.iter() {
        if ast.surface.resource_borrow_functions.contains(&spec.id)
            && let Some(body) = spec.body
        {
            liveness.function(body);
        }
    }
    checker.live_after = liveness.after;
    for spec in ast.fnspecs.iter() {
        // Program run/abandon bodies implement primitive handle discharge.
        let f = &ast.functions[spec.sf];
        if ast.surface.synthetic_file == Some(f.line.file_idx) {
            continue;
        }

        checker.track_slots = ast.surface.resource_borrow_functions.contains(&spec.id);
        checker.results = spec.rets.clone();
        if let Some(body) = spec.body {
            let mut s = State::default();
            s.1.extend(spec.params.iter().copied());
            let out = checker.eval(body, s, checker.moves_to(spec.rets.first().copied()));
            checker.exit_scope(&out, &spec.params, body);
        }
    }
    let mut errors = checker.errors;
    errors.sort_by_key(|(l, _)| (l.file_idx, l.line, l.col));
    errors.dedup_by(|a, b| {
        a.0.file_idx == b.0.file_idx && a.0.line == b.0.line && a.0.col == b.0.col && a.1 == b.1
    });
    for (l, message) in errors {
        ast.report(Diagnostic::new(l.file_idx, l.line, l.col, message));
    }
}
