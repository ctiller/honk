//! Availability of linear bindings over the typed execution graph.
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::diag::{Diagnostic, Line};

#[derive(Clone, Default)]
struct State(HashSet<VarDefId>, HashSet<VarDefId>);

#[derive(Default)]
struct Exits {
    next: Option<State>,
    returns: Option<State>,
    breaks: Option<State>,
    continues: Option<State>,
}

fn join(a: &mut Option<State>, b: Option<State>) {
    if let Some(b) = b {
        let a = a.get_or_insert_with(State::default);
        a.0.extend(b.0);
        a.1.extend(b.1);
    }
}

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

    fn needs_transfer(&self, t: TypeId) -> Option<String> {
        match &self.ast.types[t].kind {
            TypeKind::Struct { st, .. }
                if self.ast.structs[*st].is_tracked
                    && self.ast.structs[*st].discharge_req.is_none() =>
            {
                Some(self.ast.structs[*st].name.clone())
            }
            TypeKind::Enum { en, .. }
                if self.ast.enums[*en].is_tracked
                    && self.ast.enums[*en]
                        .variants
                        .iter()
                        .all(|v| v.discharge_req.is_none()) =>
            {
                Some(self.ast.enums[*en].name.clone())
            }
            TypeKind::Variant { adt, .. } => self.needs_transfer(*adt),
            _ => None,
        }
    }

    fn exit_scope(&mut self, out: &Exits, defs: &[VarDefId], at: NodeId) {
        for &v in defs {
            let Some(t) = self.ast.vardefs[v].ty else {
                continue;
            };
            let Some(name) = self.needs_transfer(t) else {
                continue;
            };
            if [&out.next, &out.returns, &out.breaks, &out.continues]
                .into_iter()
                .flatten()
                .any(|s| s.1.contains(&v))
            {
                self.errors.push((
                    self.ast
                        .surface
                        .decl_names_at
                        .get(&crate::clone::origin_of(self.ast, at))
                        .and_then(|names| {
                            self.ast.nodes[at]
                                .defs
                                .iter()
                                .position(|&d| d == v)
                                .and_then(|i| names.get(i))
                        })
                        .copied()
                        .unwrap_or(self.ast.vardefs[v].line),
                    format!(
                        "tracked value {} of type {} is dropped without discharging its obligation",
                        self.ast.vardefs[v].name, name
                    ),
                ));
            }
        }
    }

    fn mention(&mut self, n: NodeId, s: &mut State, moving: bool) {
        let Some(v) = self.binding(n) else {
            return;
        };
        if s.0.contains(&v) {
            self.errors.push((
                self.ast.nodes[n].line,
                format!(
                    "tracked value {} is used after it was moved",
                    self.ast.vardefs[v].name
                ),
            ));
        }
        if moving {
            s.0.insert(v);
            s.1.remove(&v);
        }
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
            let before = entry.0.len();
            if let Some(back) = back {
                entry.0.extend(back.0);
                entry.1.extend(back.1);
            } else {
                break;
            }
            if entry.0.len() == before {
                break;
            }
        }
        out
    }

    fn eval(&mut self, n: NodeId, mut s: State, moving: bool) -> Exits {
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
                    for v in &self.ast.nodes[n].defs {
                        s.0.remove(v);
                        s.1.insert(*v);
                    }
                }
                out
            }
            NodeKind::Return { vals, .. } => {
                let inputs = vals
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (v, self.moves_to(self.results.get(i).copied())))
                    .collect::<Vec<_>>();
                let mut out = self.sequence(inputs, s);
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
                    .unwrap_or_default();
                let mut inputs = Vec::new();
                if let NodeKind::Dot { obj, .. } = self.ast.nodes[callee].kind {
                    inputs.push(obj);
                }
                inputs.extend(args);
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
                self.sequence(inputs, s)
            }
            NodeKind::Assign { lhs, rhs, .. } => {
                let mut out = self.eval(rhs, s, true);
                if let Some(mut s) = out.next.take() {
                    if let Some(v) = self.binding(lhs) {
                        s.0.remove(&v);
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
            NodeKind::Dot { obj, .. } => self.eval(obj, s, false),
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

pub fn check(ast: &mut Ast) {
    if !ast.diagnostics.is_empty() {
        return;
    }
    let mut checker = Check {
        ast,
        linear: HashMap::new(),
        errors: Vec::new(),
        results: Vec::new(),
    };
    for spec in ast.fnspecs.iter() {
        // Program run/abandon bodies implement primitive handle discharge.
        let f = &ast.functions[spec.sf];
        if ast.sources[f.line.file_idx].0 == crate::ast::programs::SOURCE {
            continue;
        }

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
