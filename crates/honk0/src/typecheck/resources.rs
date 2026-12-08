//! Availability of linear bindings over the typed execution graph.
use crate::ast::*;
use crate::diag::{Diagnostic, Line};
use std::collections::{HashMap, HashSet};
mod bindings;
mod calls;
mod discharge;
mod evidence_judge;
mod follows;
mod length_facts;
mod place_state;
mod projections;
mod temporaries;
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
    /// A tracked local moving to an in-scope local whose live borrows all
    /// sit in exact slots: they follow it (language §9.8).
    retarget: Option<NodeId>,
    /// Statements moving a value whose exact borrows follow it: each
    /// borrow's slot and its new target (language §9.8).
    follows: HashMap<NodeId, Vec<(FieldPath, FieldPath)>>,
}

/// A tracked local's move whose borrows follow it: the source node, the
/// source, the destination place and each borrow's slot with its new target.
type Follow = (NodeId, VarDefId, FieldPath, Vec<(FieldPath, FieldPath)>);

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
                TypeKind::Refined { base, .. } => self.linear(*base),
                TypeKind::Ref { .. } => ty.excl,
                _ => false,
            };
        self.linear.insert(t, v);
        v
    }

    /// The region function a lowered catch region runs when `cond` is its
    /// test and `then_b` its call (lower_effects/catch.rs).
    fn catch_region(&self, cond: NodeId, then_b: NodeId) -> Option<FnSpecId> {
        let NodeKind::Call { callee, .. } = self.ast.nodes[cond].kind else {
            return None;
        };
        let NodeKind::Ident { name, ns } = &self.ast.nodes[callee].kind else {
            return None;
        };
        if ns != "platform" || (name != "catch_abort" && name != "catch_check") {
            return None;
        }
        let NodeKind::Block {
            ref stmts,
            tail: Some(call),
            ..
        } = self.ast.nodes[then_b].kind
        else {
            return None;
        };
        let spec = self.ast.nodes[call].call_info.as_deref()?.spec?;
        (stmts.is_empty() && self.ast.fnspecs[spec].body.is_some()).then_some(spec)
    }

    /// A region function's body run in place: its returns end the region.
    fn region(&mut self, spec: FnSpecId, s: State, moving: bool) -> Exits {
        let body = self.ast.fnspecs[spec].body.unwrap();
        let rets = self.ast.fnspecs[spec].rets.clone();
        let old_results = std::mem::replace(&mut self.results, rets);
        let mut out = self.eval(body, s, moving);
        self.results = old_results;
        join(&mut out.next, out.returns.take());
        out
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
                if normal.is_some() {
                    self.discard(n);
                }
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
                if moving {
                    self.move_through_ref(n);
                }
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
                    // A lowered `with Abort` or `with Check` region (effects
                    // §3.3, lower_effects/catch.rs) runs its body where it
                    // stands, and its handler only once the body has
                    // unwound: from the body's state, as on the body's own
                    // path (language §11.3).
                    let caught = else_b.and_then(|_| self.catch_region(cond, then_b));
                    let region = match caught {
                        Some(spec) => self.region(spec, s.clone(), moving),
                        None => self.eval(then_b, s.clone(), moving),
                    };
                    let s = match &region.next {
                        Some(after) if caught.is_some() => after.clone(),
                        _ => s,
                    };
                    out.merge(region);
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
            NodeKind::VarDecl { inits, by_ref, .. } => self.declare(n, inits, by_ref, s),
            NodeKind::Return { vals, .. } => self.ret(vals, s),
            NodeKind::Break(v) => {
                let mut out = self.sequence(v.into_iter().map(|v| (v, moving)), s);
                join(&mut out.breaks, out.next.take());
                out
            }
            NodeKind::Continue => Exits {
                continues: Some(s),
                ..Exits::default()
            },
            NodeKind::Call { callee, args, .. } => self.call(n, callee, args, s, moving),
            NodeKind::Assign { op, lhs, rhs } => self.assign(n, op, lhs, rhs, s),
            NodeKind::StructLit { inits, .. } => {
                let inputs = inits
                    .into_iter()
                    .enumerate()
                    .map(|(i, f)| (f.val, self.moves_to(self.field_type(n, i))))
                    .collect::<Vec<_>>();
                self.sequence(inputs, s)
            }
            NodeKind::ArrayLit { .. } => self.array_literal(n, s),
            NodeKind::Dot { obj, .. } => self.project(n, obj, s, moving),
            NodeKind::Index { obj, idx } => self.index(n, obj, idx, s, moving),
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
        retarget: None,
        follows: HashMap::new(),
    }
    .linear(t)
}

pub fn check(ast: &mut Ast) {
    if !ast.diagnostics.is_empty() {
        super::pool_regions::check_liveness(ast);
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
        retarget: None,
        follows: HashMap::new(),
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
            for &v in &spec.params {
                if ast.vardefs[v].ty.is_some_and(|t| checker.linear(t)) {
                    s.1.insert(v);
                }
            }
            let out = checker.eval(body, s, checker.moves_to(spec.rets.first().copied()));
            checker.exit_scope(&out, &spec.params, body);
        }
    }
    checker.collecting = false;
    checker.errors.clear();
    let mut liveness = super::resource_liveness::Liveness::new(ast, &checker.addresses);
    let mut roots = super::pool_regions::roots(ast);
    roots.extend(
        ast.fnspecs
            .iter()
            .filter(|s| ast.surface.resource_borrow_functions.contains(&s.id))
            .filter_map(|s| s.body),
    );
    for body in roots {
        liveness.function(body);
    }
    checker.live_after = liveness.after;
    let pool_errors = liveness.pool_errors;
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
            for &v in &spec.params {
                if ast.vardefs[v].ty.is_some_and(|t| checker.linear(t)) {
                    s.1.insert(v);
                }
            }
            let out = checker.eval(body, s, checker.moves_to(spec.rets.first().copied()));
            checker.exit_scope(&out, &spec.params, body);
        }
    }
    let follows = std::mem::take(&mut checker.follows);
    let mut errors = checker.errors;
    errors.extend(pool_errors);
    errors.sort_by_key(|(l, _)| (l.file_idx, l.line, l.col));
    errors.dedup_by(|a, b| {
        a.0.file_idx == b.0.file_idx && a.0.line == b.0.line && a.0.col == b.0.col && a.1 == b.1
    });
    if errors.is_empty() {
        follows::apply(ast, &follows);
    }
    for (l, message) in errors {
        ast.report(Diagnostic::new(l.file_idx, l.line, l.col, message));
    }
    if ast.diagnostics.is_empty() {
        evidence_judge::judge_evidence(ast); // (proofs §4.8)
    }
}
