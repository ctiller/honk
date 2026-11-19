//! Backward binding liveness over the same typed execution paths as availability.
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::token::TType;

type Live = HashSet<FieldPath>;

#[derive(Clone, Default)]
struct Targets {
    returns: Live,
    breaks: Live,
    continues: Live,
}

pub(super) struct Liveness<'a> {
    ast: &'a Ast,
    addresses: &'a HashMap<NodeId, super::resource_slots::Targets>,
    pool_roots: HashSet<NodeId>,
    pub after: HashMap<NodeId, Live>,
    pub pool_errors: Vec<(crate::diag::Line, String)>,
    entries: HashMap<NodeId, Live>,
    active: HashSet<NodeId>,
}

/// Include continuations of resolved callers of the selected bodies.
pub(super) fn caller_roots(ast: &Ast, mut roots: HashSet<NodeId>) -> HashSet<NodeId> {
    if roots.is_empty() {
        return roots;
    }
    loop {
        let mut grew = false;
        for body in ast.fnspecs.iter().filter_map(|s| s.body) {
            if roots.contains(&body) {
                continue;
            }
            let mut work = vec![body];
            let mut seen = HashSet::new();
            while let Some(n) = work.pop() {
                if !seen.insert(n) {
                    continue;
                }
                if matches!(
                    ast.nodes[n].kind,
                    NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
                ) {
                    continue;
                }
                if let Some(info) = &ast.nodes[n].call_info {
                    let called = info.spec.and_then(|s| ast.fnspecs[s].body).or(info.fv_body);
                    if called.is_some_and(|b| roots.contains(&b)) {
                        grew |= roots.insert(body);
                        break;
                    }
                }
                crate::clone::children(ast, n, |c| work.push(c));
            }
        }
        if !grew {
            return roots;
        }
    }
}

impl<'a> Liveness<'a> {
    pub fn new(
        ast: &'a Ast,
        addresses: &'a HashMap<NodeId, super::resource_slots::Targets>,
    ) -> Self {
        Self {
            ast,
            addresses,
            pool_roots: super::pool_regions::roots(ast),
            after: HashMap::new(),
            pool_errors: Vec::new(),
            entries: HashMap::new(),
            active: HashSet::new(),
        }
    }

    fn places(&self, n: NodeId) -> Vec<FieldPath> {
        self.addresses
            .get(&n)
            .map(|t| t.places.iter().cloned().collect())
            .unwrap_or_else(|| {
                super::resource_places::place(self.ast, n)
                    .into_iter()
                    .collect()
            })
    }

    fn sequence(
        &mut self,
        ns: impl DoubleEndedIterator<Item = NodeId>,
        mut live: Live,
        targets: &Targets,
    ) -> Live {
        for n in ns.rev() {
            live = self.eval(n, live, targets);
        }
        live
    }

    fn defers(&mut self, ds: &[NodeId], mut live: Live, targets: &Targets) -> Live {
        for &d in ds {
            live = self.eval(d, live, targets);
        }
        live
    }

    fn block(
        &mut self,
        stmts: &[NodeId],
        tail: Option<NodeId>,
        after: Live,
        targets: &Targets,
    ) -> Live {
        let mut ds = Vec::new();
        let mut prefixes = Vec::new();
        for &n in stmts {
            prefixes.push(ds.len());
            if let NodeKind::Defer(body) = self.ast.nodes[n].kind {
                ds.push(body);
            }
        }
        let mut live = self.defers(&ds, after, targets);
        if let Some(t) = tail {
            let local = Targets {
                returns: self.defers(&ds, targets.returns.clone(), targets),
                breaks: self.defers(&ds, targets.breaks.clone(), targets),
                continues: self.defers(&ds, targets.continues.clone(), targets),
            };
            live = self.eval(t, live, &local);
        }
        for (&n, &prefix) in stmts.iter().zip(&prefixes).rev() {
            if matches!(self.ast.nodes[n].kind, NodeKind::Defer(_)) {
                continue;
            }
            let local = Targets {
                returns: self.defers(&ds[..prefix], targets.returns.clone(), targets),
                breaks: self.defers(&ds[..prefix], targets.breaks.clone(), targets),
                continues: self.defers(&ds[..prefix], targets.continues.clone(), targets),
            };
            live = self.eval(n, live, &local);
        }
        live
    }

    fn looping(
        &mut self,
        cond: Option<NodeId>,
        body: NodeId,
        after: Live,
        targets: &Targets,
        may_skip: bool,
    ) -> Live {
        let mut head = if may_skip { after.clone() } else { Live::new() };
        loop {
            let local = Targets {
                returns: targets.returns.clone(),
                breaks: after.clone(),
                continues: head.clone(),
            };
            let mut live = self.eval(body, head.clone(), &local);
            if may_skip {
                live.extend(after.iter().cloned());
            }
            if let Some(c) = cond {
                live = self.eval(c, live, targets);
            }
            let before = head.len();
            head.extend(live);
            if head.len() == before {
                return head;
            }
        }
    }

    fn write_address(&mut self, n: NodeId, live: Live, targets: &Targets) -> Live {
        match self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => live,
            NodeKind::Dot { obj, .. } => self.address(obj, live, targets),
            NodeKind::Index { obj, idx } => {
                let before = self.eval(idx, live, targets);
                self.address(obj, before, targets)
            }
            _ => self.eval(n, live, targets),
        }
    }

    // A known projection already names the borrowed subplace. Walking its base
    // must not also turn a later sibling-field use into a whole-owner borrow.
    fn projected_address(&mut self, n: NodeId, live: Live, targets: &Targets) -> Live {
        match self.ast.nodes[n].kind {
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => self.projected_address(expr, live, targets),
            NodeKind::Ident { .. } => live,
            NodeKind::Dot { obj, .. } => self.projected_address(obj, live, targets),
            NodeKind::Index { obj, idx } => {
                let before = self.eval(idx, live, targets);
                self.projected_address(obj, before, targets)
            }
            _ => self.eval(n, live, targets),
        }
    }

    fn address(&mut self, n: NodeId, live: Live, targets: &Targets) -> Live {
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            return self.address(expr, live, targets);
        }
        if self.ast.nodes[n]
            .expr_type
            .is_some_and(|t| self.ast.types[t].is_ref_or_slice())
        {
            if let Some(mut p) = super::resource_places::place(self.ast, n) {
                let mut live = live;
                p.1.push(usize::MAX);
                live.insert(p);
                return match self.ast.nodes[n].kind {
                    NodeKind::Dot { obj, .. } => self.address(obj, live, targets),
                    NodeKind::Index { obj, idx } => {
                        let live = self.eval(idx, live, targets);
                        self.address(obj, live, targets)
                    }
                    NodeKind::Ident { .. } => live,
                    _ => self.eval(n, live, targets),
                };
            }
            return self.eval(n, live, targets);
        }
        match self.ast.nodes[n].kind {
            NodeKind::Ident { .. } => live,
            NodeKind::Dot { obj, .. } => self.address(obj, live, targets),
            NodeKind::Index { obj, idx } => {
                let before = self.eval(idx, live, targets);
                self.address(obj, before, targets)
            }
            _ => self.eval(n, live, targets),
        }
    }

    fn eval(&mut self, n: NodeId, live: Live, targets: &Targets) -> Live {
        let before = self.eval_inner(n, live, targets);
        if let Some(installation) = self.ast.surface.pool_installations.get(&n) {
            for (var, cap) in &installation.bindings {
                if before.iter().any(|p| p.0 == *var) {
                    let name = &self.ast.vardefs[*var].name;
                    self.pool_errors.push((
                        crate::clone::loc_of_node(self.ast, n).0,
                        format!("nested handler for {cap} while {name} names the outer pool and is still live (§3.7)"),
                    ));
                }
            }
        }
        before
    }

    fn eval_inner(&mut self, n: NodeId, mut live: Live, targets: &Targets) -> Live {
        self.after
            .entry(n)
            .or_default()
            .extend(live.iter().cloned());
        match self.ast.nodes[n].kind.clone() {
            NodeKind::Ident { .. } => {
                if let Some(v) = self.ast.nodes[n].vdef {
                    live.insert((v, Vec::new()));
                }
                live
            }
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => live,
            NodeKind::Block { stmts, tail, .. } => self.block(&stmts, tail, live, targets),
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                let mut before = self.eval(then_b, live.clone(), targets);
                before.extend(else_b.map_or(live.clone(), |b| self.eval(b, live, targets)));
                self.eval(cond, before, targets)
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let mut before = Live::new();
                for arm in arms {
                    if let Some(b) = arm.body {
                        before.extend(self.eval(b, live.clone(), targets));
                    }
                }
                self.eval(scrutinee, before, targets)
            }
            NodeKind::While { cond, body } => self.looping(Some(cond), body, live, targets, true),
            NodeKind::LoopExpr { body } => self.looping(None, body, live, targets, false),
            NodeKind::ForLoop { iter, body, .. } => {
                let before = self.looping(None, body, live, targets, true);
                self.eval(iter, before, targets)
            }
            NodeKind::VarDecl { inits, .. } => {
                for v in &self.ast.nodes[n].defs {
                    live.retain(|(root, _)| root != v);
                }
                self.sequence(inits.into_iter(), live, targets)
            }
            NodeKind::Assign { op, lhs, rhs } => {
                let replace = op == TType::DotAssign
                    || self.ast.nodes[lhs]
                        .expr_type
                        .is_some_and(|t| !self.ast.types[t].is_ref_or_slice());
                if replace {
                    let places = self.places(lhs);
                    if places.len() == 1 && !self.addresses.get(&lhs).is_some_and(|t| t.unknown) {
                        let place = &places[0];
                        live.retain(|p| p.0 != place.0 || !p.1.starts_with(&place.1));
                    }
                    let before = self.eval(rhs, live, targets);
                    self.write_address(lhs, before, targets)
                } else {
                    let before = self.eval(rhs, live, targets);
                    self.eval(lhs, before, targets)
                }
            }
            NodeKind::Dot { obj, .. } => {
                let places = self.places(n);
                live.extend(places.iter().cloned());
                if places.is_empty() {
                    self.address(obj, live, targets)
                } else {
                    self.projected_address(obj, live, targets)
                }
            }
            NodeKind::Index { obj, idx } => {
                let places = self.places(n);
                live.extend(places.iter().cloned());
                let before = self.eval(idx, live, targets);
                if places.is_empty() {
                    self.address(obj, before, targets)
                } else {
                    self.projected_address(obj, before, targets)
                }
            }
            NodeKind::Return { vals, .. } => {
                self.sequence(vals.into_iter(), targets.returns.clone(), targets)
            }
            NodeKind::Break(v) => self.sequence(v.into_iter(), targets.breaks.clone(), targets),
            NodeKind::Continue => targets.continues.clone(),
            NodeKind::Call { callee, args, .. } => {
                let info = self.ast.nodes[n].call_info.as_deref();
                let spec = info.and_then(|i| i.spec).map(|i| &self.ast.fnspecs[i]);
                let body = spec
                    .and_then(|s| s.body)
                    .or_else(|| info.and_then(|i| i.fv_body));
                let params = spec
                    .map(|s| s.params.clone())
                    .or_else(|| info.map(|i| i.fv_params.clone()))
                    .unwrap_or_default();
                let mut inputs = Vec::new();
                if let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind {
                    inputs.push(obj);
                }
                inputs.extend(args);
                let known = body.is_some_and(|b| !self.active.contains(&b));
                if let Some(body) = body.filter(|_| known) {
                    let relevant = self.pool_roots.contains(&body)
                        || spec.is_none_or(|s| {
                            s.env_reads.iter().any(|e| {
                                !self.ast.vardefs[e.var].is_global
                                    || self.ast.vardefs[e.var].ty.is_some_and(|t| {
                                        !super::resource_slots::shape(self.ast, t).is_empty()
                                            || super::resources::is_linear(self.ast, t)
                                    })
                            }) || s.params.iter().any(|&v| {
                                self.ast.vardefs[v].ty.is_some_and(|t| {
                                    !super::resource_slots::shape(self.ast, t).is_empty()
                                        || super::resources::is_linear(self.ast, t)
                                })
                            })
                        });
                    let has_ref_place = (0..params.len()).any(|i| {
                        params
                            .get(i)
                            .and_then(|&v| self.ast.vardefs[v].ty)
                            .is_some_and(|t| self.ast.types[t].is_ref_or_slice())
                            && inputs
                                .get(i)
                                .and_then(|&arg| super::resource_places::place(self.ast, arg))
                                .is_some()
                    });
                    let callee_live = if !relevant && !has_ref_place {
                        Live::new()
                    } else if !relevant {
                        self.function(body)
                    } else {
                        self.active.insert(body);
                        let local = Targets {
                            returns: live.clone(),
                            ..Targets::default()
                        };
                        let out = self.eval(body, live.clone(), &local);
                        self.active.remove(&body);
                        out
                    };
                    let mut mapped = if !relevant { live } else { Live::new() };
                    for p in callee_live {
                        if let Some(i) = params.iter().position(|&v| v == p.0) {
                            if params
                                .get(i)
                                .and_then(|&v| self.ast.vardefs[v].ty)
                                .is_some_and(|t| self.ast.types[t].is_ref_or_slice())
                                && let Some(&arg) = inputs.get(i)
                                && let Some(mut actual) =
                                    super::resource_places::place(self.ast, arg)
                            {
                                actual.1.extend(p.1);
                                mapped.insert(actual);
                            }
                        } else if relevant {
                            mapped.insert(p);
                        }
                    }
                    live = mapped;
                } else if let Some(spec) = spec {
                    live.extend(spec.env_reads.iter().map(|e| (e.var, Vec::new())));
                }
                for (i, &arg) in inputs.iter().enumerate().rev() {
                    let lend = known
                        && params
                            .get(i)
                            .and_then(|&v| self.ast.vardefs[v].ty)
                            .is_some_and(|t| self.ast.types[t].is_ref_or_slice());
                    live = if lend {
                        self.address(arg, live, targets)
                    } else {
                        self.eval(arg, live, targets)
                    };
                }
                live
            }
            NodeKind::WithExpr {
                handler_args, body, ..
            } => {
                let before = self.eval(body, live, targets);
                self.sequence(handler_args.into_iter(), before, targets)
            }
            _ => {
                let mut ns = Vec::new();
                crate::clone::children(self.ast, n, |c| ns.push(c));
                self.sequence(ns.into_iter(), live, targets)
            }
        }
    }

    pub fn function(&mut self, body: NodeId) -> Live {
        if let Some(entry) = self.entries.get(&body) {
            return entry.clone();
        }
        self.active.insert(body);
        let entry = self.eval(body, Live::new(), &Targets::default());
        self.active.remove(&body);
        self.entries.insert(body, entry.clone());
        entry
    }
}
