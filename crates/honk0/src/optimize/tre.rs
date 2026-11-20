//! A `become` self call reuses the frame (language §7.12): the function's
//! body becomes a loop, and each such `become f(args)` evaluates its
//! arguments into the next activation's parameters and continues it.
//!
//! The body `B` of `fn f(p...)` becomes
//!
//! ```text
//! var t = p; ...            (one per parameter some become passes anew)
//! loop { p = t; ...  B' }   (`.=` for a reference or slice parameter)
//! ```
//!
//! where each `become f(a...)` in `B` is `{ t = a; ...  continue; }`. The
//! arguments are evaluated first; leaving the loop's body then runs the
//! frame's pending `defer` blocks and releases its data-stack regions, and
//! only then do the parameters take the new values (§7.12 "Order").
//!
//! A `become` inside a loop of `B`'s own is `{ t = a; ...  go = true;
//! break; }`, and each such loop is followed by `if go { continue; }` (or
//! `if go { break; }` inside another), with `go` cleared at the top.

use std::collections::HashMap;

use crate::ast::*;
use crate::clone::walk::{children, run_children};
use crate::diag::Line;
use crate::optimize::state::*;
use crate::token::TType;

pub use super::tre_analysis::*;

pub struct TailRecursion<'a> {
    pub ast: &'a mut Ast,
    pub sp: FnSpecId,
    pub facts: &'a mut HashMap<VarDefId, VarFacts>,
    pub tail_loops: &'a mut i32,
    pub tails: HashMap<NodeId, Tail>,
    /// Each rebound parameter's variable holding the next activation's value.
    pub tmps: HashMap<VarDefId, VarDefId>,
    /// The body's own loops a step leaves (for a loop that is a
    /// declaration's initializer, that declaration), each with the loop
    /// enclosing it if there is one, which the check after it leaves; and
    /// the flag the steps in them set.
    pub loops: HashMap<NodeId, Option<NodeId>>,
    pub go: Option<VarDefId>,
    /// For each loop of a value a step leaves, a variable of its type the
    /// `break` carries (declared, never set: the value is never used, as
    /// the check after the declaration it initializes continues the frame).
    pub dummies: HashMap<NodeId, VarDefId>,
}

/// What `collect` tracks on its way down.
#[derive(Default)]
pub struct Path {
    /// The body's own loops around here.
    loops: Vec<NodeId>,
    /// Loops that are void statements of a block (a check can follow them).
    stmts: std::collections::HashSet<NodeId>,
    /// Inside an early-exit block within one of those loops (whose `break`
    /// it would take).
    early: bool,
    /// Loops of a fixed value that initialize a declaration, which is a
    /// block's statement: each with that declaration.
    decls: HashMap<NodeId, NodeId>,
}

impl<'a> TailRecursion<'a> {
    pub fn new(
        ast: &'a mut Ast,
        sp: FnSpecId,
        facts: &'a mut HashMap<VarDefId, VarFacts>,
        tail_loops: &'a mut i32,
    ) -> Self {
        Self {
            ast,
            sp,
            facts,
            tail_loops,
            tails: HashMap::new(),
            tmps: HashMap::new(),
            loops: HashMap::new(),
            go: None,
            dummies: HashMap::new(),
        }
    }

    fn stmt(&mut self, kind: NodeKind, ln: Line) -> NodeId {
        let id = self.ast.new_node(kind, ln);
        self.ast.nodes[id].expr_type = Some(self.ast.void_type);
        id
    }

    fn assign(&mut self, op: TType, lhs: NodeId, rhs: NodeId, ln: Line) -> NodeId {
        self.stmt(NodeKind::Assign { op, lhs, rhs }, ln)
    }

    fn block(&mut self, stmts: Vec<NodeId>, ln: Line) -> NodeId {
        let kind = NodeKind::Block {
            stmts,
            tail: None,
            broken_at: 0,
        };
        self.stmt(kind, ln)
    }

    fn vardecl(&mut self, def: VarDefId, init: NodeId, ln: Line) -> NodeId {
        let (names, ty) = (
            vec![self.ast.vardefs[def].name.clone()],
            self.ast.vardefs[def].ty,
        );
        let kind = NodeKind::VarDecl {
            is_var: true,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names,
            ns: String::new(),
            ty,
            inits: vec![init],
            doc: String::new(),
        };
        let vd = self.stmt(kind, ln);
        self.ast.nodes[vd].defs = vec![def].into();
        vd
    }

    /// `var v: T;`, a fixed variable declared without a value.
    fn decl_uninit(&mut self, def: VarDefId, ln: Line) -> NodeId {
        let vd = self.vardecl(def, 0, ln);
        if let NodeKind::VarDecl { inits, .. } = &mut self.ast.nodes[vd].kind {
            inits.clear();
        }
        vd
    }

    fn ret(&mut self, val: NodeId, ln: Line) -> NodeId {
        let kind = NodeKind::Return {
            vals: vec![val],
            from: "".into(),
            ns: "".into(),
        };
        let r = self.stmt(kind, ln);
        self.ast.nodes[r].target = Some(self.ast.fnspecs[self.sp].sf);
        self.ast.nodes[r].target_spec = Some(self.sp);
        r
    }

    pub fn self_call(&self, n: NodeId) -> Option<NodeId> {
        let info = self.ast.nodes[n].call_info.as_ref()?;
        (info.builtin < 0 && info.dispatch.is_empty() && info.spec == Some(self.sp)).then_some(n)
    }

    /// A reference or slice parameter is rebound (`.=`), any other assigned.
    fn is_view(&self, p: VarDefId) -> bool {
        self.ast.vardefs[p].ty.is_some_and(|t| {
            matches!(
                self.ast.types[t].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            )
        })
    }

    fn bind_op(&self, p: VarDefId) -> TType {
        [TType::Assign, TType::DotAssign][self.is_view(p) as usize]
    }

    /// Whether the loop can carry parameter `p`: a fixed value (what a
    /// `become` passes by value, §7.12), or a reference or slice, whose
    /// argument typecheck has shown is rooted outside the frame.
    pub fn rebindable(&self, p: VarDefId) -> bool {
        let pv = &self.ast.vardefs[p];
        let Some(ty) = pv.ty else { return false };
        match &self.ast.types[ty].kind {
            // (A `varint` relative reference is written only at
            // construction, §3.9; a fixed-width one re-encodes.)
            TypeKind::Ref {
                len_storage: Some(crate::token::IntStorage::Varint),
                ..
            } => false,
            TypeKind::Ref { .. } | TypeKind::Slice { .. } => {
                pv.reusable == 0 && pv.ref_prov.reusable == 0
            }
            _ => super::basecase::fixed_type_of(self.ast, ty),
        }
    }

    pub fn abandons(&self, n: NodeId, breaks: bool) -> bool {
        let (node, sf) = (&self.ast.nodes[n], self.ast.fnspecs[self.sp].sf);
        if (matches!(node.kind, NodeKind::Return { .. }) && node.target == Some(sf))
            || (breaks && matches!(node.kind, NodeKind::Break(_)))
        {
            return true;
        }
        if let NodeKind::ForLoop { iter, body, .. } = node.kind {
            return self.abandons(iter, breaks) || self.abandons(body, false);
        }
        let lp = matches!(
            node.kind,
            NodeKind::While { .. } | NodeKind::LoopExpr { .. } | NodeKind::EarlyBlock(_)
        );
        let mut found = false;
        run_children(self.ast, n, |ch| {
            found = found || self.abandons(ch, breaks && !lp)
        });
        found
    }

    /// The parameters self call `c` passes anew, with their arguments; false
    /// if the loop cannot carry one.
    pub fn rebinds(&self, c: NodeId, out: &mut Vec<(VarDefId, NodeId)>) -> bool {
        let (an, params) = (
            self.ast.value_arg_nodes(c),
            &self.ast.fnspecs[self.sp].params,
        );
        if an.len() != params.len() || self.abandons(c, true) {
            return false;
        }
        for (&p, &arg) in params.iter().zip(&an) {
            // (A parameter passed on unchanged; no argument rebinds a view.)
            if self.ast.nodes[arg].vdef == Some(p)
                && (self.is_view(p) || Optimizer::unwritten(self.ast, self.facts, p))
            {
                continue;
            }
            if !self.rebindable(p) {
                return false;
            }
            out.push((p, arg));
        }
        true
    }

    fn var_ref(&mut self, v: VarDefId, ln: Line) -> NodeId {
        let (name, ty) = (self.ast.vardefs[v].name.clone(), self.ast.vardefs[v].ty);
        let id = self.ast.new_node(
            NodeKind::Ident {
                name,
                ns: "".into(),
            },
            ln,
        );
        self.ast.nodes[id].vdef = Some(v);
        self.ast.nodes[id].expr_type = ty;
        id
    }

    fn clone_tmp_var(&mut self, p: VarDefId) -> VarDefId {
        let mut nv = self.ast.vardefs[p].clone();
        (nv.is_param, nv.is_var, nv.captured, nv.owner_spec) = (false, true, false, Some(self.sp));
        nv.name = format!("{}__next", nv.name);
        let id = self.ast.vardefs.len();
        self.ast.vardefs.push(nv);
        id
    }

    pub fn step(&mut self, r: NodeId, tl: Tail) -> NodeId {
        let ln = self.ast.nodes[r].line;
        let mut rb = Vec::new();
        self.rebinds(tl.call, &mut rb);
        let mut stmts = Vec::new();
        for (p, arg) in rb {
            let t = self.tmps[&p];
            let target = self.var_ref(t, ln);
            let op = self.bind_op(p);
            stmts.push(self.assign(op, target, arg, ln));
        }
        if tl.in_loop {
            let go = self.go.unwrap();
            stmts.push(self.set_go(go, true, ln));
            let brk = self.break_of(tl.inner, ln);
            stmts.push(brk);
        } else {
            stmts.push(self.stmt(NodeKind::Continue, ln));
        }
        self.block(stmts, ln)
    }

    fn set_go(&mut self, go: VarDefId, v: bool, ln: Line) -> NodeId {
        let lhs = self.var_ref(go, ln);
        let rhs = self.ast.new_node(NodeKind::BoolLit(v), ln);
        self.ast.nodes[rhs].expr_type = Some(self.ast.bool_type);
        self.assign(TType::Assign, lhs, rhs, ln)
    }

    /// A `break` out of loop `l`, carrying its dummy if `l` has a value.
    fn break_of(&mut self, l: NodeId, ln: Line) -> NodeId {
        let val = self.dummies.get(&l).copied().map(|d| self.var_ref(d, ln));
        self.stmt(NodeKind::Break(val), ln)
    }

    /// `if go { continue; }` after a loop a step leaves (`break` out of the
    /// loop `outer` around it, if there is one).
    fn go_check(&mut self, outer: Option<NodeId>, ln: Line) -> NodeId {
        let cond = self.var_ref(self.go.unwrap(), ln);
        let j = match outer {
            Some(l) => self.break_of(l, ln),
            None => self.stmt(NodeKind::Continue, ln),
        };
        let then_b = self.block(vec![j], ln);
        self.stmt(
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b: None,
            },
            ln,
        )
    }

    pub fn rw_slot(&mut self, slot: &mut NodeId) {
        if let Some(&tail) = self.tails.get(slot) {
            *slot = self.step(*slot, tail);
        }
        self.rw_walk(*slot);
    }

    pub fn rw_walk(&mut self, n: NodeId) {
        match &self.ast.nodes[n].kind {
            NodeKind::Block { stmts, tail, .. } => {
                let (orig, had_tail) = (stmts.len(), tail.is_some());
                let mut v: Vec<_> = stmts.iter().chain(tail).copied().collect();
                for s in &mut v {
                    self.rw_slot(s);
                }
                // A loop a step leaves is followed by the check of `go`.
                let mut out = Vec::new();
                let mut moved_tail = false;
                for (i, &s) in v.iter().enumerate() {
                    out.push(s);
                    if let Some(&outer) = self.loops.get(&s) {
                        let ln = self.ast.nodes[s].line;
                        out.push(self.go_check(outer, ln));
                        moved_tail |= i == orig;
                    }
                }
                if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[n].kind {
                    if had_tail && !moved_tail {
                        *tail = out.pop();
                    } else {
                        *tail = None;
                    }
                    *stmts = out;
                }
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                let (tb, mut eb) = (*then_b, *else_b);
                self.rw_walk(tb);
                if let Some(s) = eb.as_mut() {
                    self.rw_slot(s)
                }
                if let NodeKind::IfExpr { else_b, .. } = &mut self.ast.nodes[n].kind {
                    *else_b = eb;
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let sc = *scrutinee;
                let mut b: Vec<_> = arms.iter().filter_map(|a| a.body).collect();
                self.rw_walk(sc);
                for s in &mut b {
                    self.rw_slot(s);
                }
                if let NodeKind::MatchExpr { arms, .. } = &mut self.ast.nodes[n].kind {
                    let mut it = b.into_iter();
                    for a in arms.iter_mut().filter(|a| a.body.is_some()) {
                        a.body = it.next();
                    }
                }
            }
            _ => {
                let mut kids = Vec::new();
                run_children(self.ast, n, |ch| kids.push(ch));
                kids.into_iter().for_each(|ch| self.rw_walk(ch));
            }
        }
    }

    /// Whether the body holds a self call and nothing that rules the loop
    /// out (a callee needing this activation, as `return … from` does).
    pub fn applicable(&self, n: NodeId, selfcalls: &mut bool) -> bool {
        let node = &self.ast.nodes[n];
        if let Some(info) = &node.call_info {
            *selfcalls |= self.self_call(n).is_some();
            let bad = |sp| self.ast.fnspecs[sp].needs.contains(&self.sp);
            if (info.builtin < 0 && info.spec.is_some_and(bad))
                || info.dispatch.iter().any(|&s| bad(s))
            {
                return false;
            }
        }
        let mut ok = true;
        run_children(self.ast, n, |ch| ok = ok && self.applicable(ch, selfcalls));
        ok
    }

    /// The self call a `become` at `n` makes, if `n` is one.
    fn become_at(&self, n: NodeId) -> Option<NodeId> {
        let (node, sf) = (&self.ast.nodes[n], self.ast.fnspecs[self.sp].sf);
        let marked = |r: NodeId, k: usize| {
            self.ast.nodes[r].target == Some(sf)
                && matches!(&self.ast.nodes[r].kind, NodeKind::Return { vals, ns, .. }
                    if vals.len() == k && ns == crate::parser::capability::EXIT_BECOME)
        };
        match &node.kind {
            NodeKind::Return { vals, .. } if marked(n, 1) => self.self_call(vals[0]),
            // (`become f(..)` of no result: the call, then a marked return.)
            NodeKind::Block {
                stmts, tail: None, ..
            } => match stmts[..] {
                [c, r] if marked(r, 0) => self.self_call(c),
                _ => None,
            },
            _ => None,
        }
    }

    /// The loop declaration `s` is initialized by, if it declares one
    /// variable and the loop's value is fixed (so a dummy of its type can
    /// be declared without a value).
    fn value_loop_init(&self, s: NodeId) -> Option<NodeId> {
        let NodeKind::VarDecl { inits, .. } = &self.ast.nodes[s].kind else {
            return None;
        };
        let (&[l], 1) = (&inits[..], self.ast.nodes[s].defs.len()) else {
            return None;
        };
        let lt = self.ast.nodes[l].expr_type?;
        (matches!(self.ast.nodes[l].kind, NodeKind::LoopExpr { .. })
            && !matches!(self.ast.types[lt].kind, TypeKind::Void)
            && super::basecase::fixed_type_of(self.ast, lt))
        .then_some(l)
    }

    /// The `become` self calls of the body, outside function values; the
    /// loops of its own they are in are recorded in `self.loops`.
    pub fn collect(&mut self, n: NodeId, path: &mut Path, found: &mut Vec<(NodeId, Tail)>) {
        if let Some(call) = self.become_at(n) {
            // A step leaves the loops around it by `break`: each must be a
            // block's statement, with no early-exit block taking it.
            let ok = path.loops.iter().all(|l| path.stmts.contains(l)) && !path.early;
            if ok {
                for (i, &l) in path.loops.iter().enumerate() {
                    let at = path.decls.get(&l).copied().unwrap_or(l);
                    self.loops
                        .insert(at, i.checked_sub(1).map(|o| path.loops[o]));
                }
                let (in_loop, inner) = (!path.loops.is_empty(), path.loops.last().copied());
                let inner = inner.unwrap_or_default();
                found.push((
                    n,
                    Tail {
                        call,
                        in_loop,
                        inner,
                    },
                ));
            }
            return;
        }
        let node = &self.ast.nodes[n];
        if let NodeKind::Call { callee, args, .. } = &node.kind {
            // (Not into a function value's body.)
            let (c, args) = (*callee, args.clone());
            self.collect(c, path, found);
            args.iter().for_each(|&a| self.collect(a, path, found));
            return;
        }
        if let NodeKind::Block { stmts, tail, .. } = &node.kind {
            for &s in stmts.iter().chain(tail) {
                let k = &self.ast.nodes[s];
                let void = k
                    .expr_type
                    .is_none_or(|t| matches!(self.ast.types[t].kind, TypeKind::Void));
                let lp = matches!(
                    k.kind,
                    NodeKind::While { .. } | NodeKind::LoopExpr { .. } | NodeKind::ForLoop { .. }
                );
                if lp && void {
                    path.stmts.insert(s);
                }
                if let Some(l) = self.value_loop_init(s) {
                    path.stmts.insert(l);
                    path.decls.insert(l, s);
                }
            }
        }
        let is_lp = matches!(
            node.kind,
            NodeKind::While { .. } | NodeKind::LoopExpr { .. } | NodeKind::ForLoop { .. }
        );
        let early = matches!(node.kind, NodeKind::EarlyBlock(_)) && !path.loops.is_empty();
        if is_lp {
            path.loops.push(n);
        }
        let saved = path.early;
        path.early |= early;
        let mut kids = Vec::new();
        children(self.ast, n, |ch| kids.push(ch));
        for ch in kids {
            self.collect(ch, path, found);
        }
        path.early = saved;
        if is_lp {
            path.loops.pop();
        }
    }

    pub fn run(&mut self) {
        let Some(body) = self.ast.fnspecs[self.sp].body else {
            return;
        };
        let mut selfcalls = false;
        if !self.applicable(body, &mut selfcalls) || !selfcalls {
            return;
        }
        let tail = match self.ast.nodes[body].kind {
            NodeKind::Block { tail: Some(t), .. } => {
                let nd = &self.ast.nodes[t];
                let void = nd
                    .expr_type
                    .is_none_or(|y| matches!(self.ast.types[y].kind, TypeKind::Void));
                let if1 = matches!(nd.kind, NodeKind::IfExpr { else_b: None, .. });
                (!void && !if1).then_some(t)
            }
            _ => None,
        };

        let mut found = Vec::new();
        self.collect(body, &mut Path::default(), &mut found);
        let cands: Vec<_> = found
            .into_iter()
            .filter(|&(_, tl)| self.rebinds(tl.call, &mut Vec::new()))
            .collect();
        if cands.is_empty() {
            return;
        }

        if let Some(t) = tail {
            let t_line = self.ast.nodes[t].line;
            let r = self.ret(t, t_line);
            if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
                stmts.push(r);
                *tail = None;
            }
            self.ast.nodes[body].expr_type = Some(self.ast.void_type);
        }

        let body_ln = self.ast.nodes[body].line;
        let mut rebound: Vec<VarDefId> = Vec::new();
        for &(_, tl) in &cands {
            let mut rb = Vec::new();
            self.rebinds(tl.call, &mut rb);
            for (p, _) in rb {
                if !rebound.contains(&p) {
                    rebound.push(p);
                }
            }
        }
        let (mut pre, mut top) = (Vec::new(), Vec::new());
        for p in rebound {
            let t = self.clone_tmp_var(p);
            let init = self.var_ref(p, body_ln);
            pre.push(self.vardecl(t, init, body_ln));
            let (lhs, rhs) = (self.var_ref(p, body_ln), self.var_ref(t, body_ln));
            let op = self.bind_op(p);
            top.push(self.assign(op, lhs, rhs, body_ln));
            self.tmps.insert(p, t);
            self.facts.entry(p).or_default().writes += 1;
            self.facts.entry(t).or_default().writes += 1;
        }
        if !self.loops.is_empty() {
            let go = self.ast.vardefs.len();
            self.ast.vardefs.push(VarDef {
                name: "__become_go".into(),
                ty: Some(self.ast.bool_type),
                is_var: true,
                owner_spec: Some(self.sp),
                ..Default::default()
            });
            self.go = Some(go);
            self.facts.entry(go).or_default().writes += 2;
            let init = self.ast.new_node(NodeKind::BoolLit(false), body_ln);
            self.ast.nodes[init].expr_type = Some(self.ast.bool_type);
            pre.push(self.vardecl(go, init, body_ln));
            top.push(self.set_go(go, false, body_ln));
        }
        let mut vloops: Vec<NodeId> = self.loops.values().flatten().copied().collect();
        vloops.extend(
            cands
                .iter()
                .filter(|(_, t)| t.in_loop)
                .map(|(_, t)| t.inner),
        );
        vloops.sort();
        vloops.dedup();
        for l in vloops {
            let Some(ty) = self.ast.nodes[l].expr_type else {
                continue;
            };
            if matches!(self.ast.types[ty].kind, TypeKind::Void) {
                continue;
            }
            let d = self.ast.vardefs.len();
            self.ast.vardefs.push(VarDef {
                name: "__become_val".into(),
                ty: Some(ty),
                is_var: true,
                tre_dummy: true,
                owner_spec: Some(self.sp),
                ..Default::default()
            });
            pre.push(self.decl_uninit(d, body_ln));
            self.dummies.insert(l, d);
        }
        self.tails.extend(cands);
        self.rw_walk(body);

        let mut inner_stmts = top;
        if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
            inner_stmts.extend(std::mem::take(stmts).into_iter().chain(tail.take()));
        }
        if !inner_stmts.last().is_some_and(|&l| diverges(self.ast, l)) {
            inner_stmts.push(self.stmt(NodeKind::Break(None), body_ln));
        }
        let inner = self.block(inner_stmts, body_ln);
        let loop_expr = self.stmt(NodeKind::LoopExpr { body: inner }, body_ln);
        pre.push(loop_expr);
        if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
            *stmts = pre;
            *tail = None;
        }
        self.ast.nodes[body].expr_type = Some(self.ast.void_type);
        *self.tail_loops += 1;
    }
}

impl<'a> Optimizer<'a> {
    pub fn has_become(&self, body: NodeId) -> bool {
        let mut pending = vec![body];
        while let Some(n) = pending.pop() {
            if matches!(&self.ast.nodes[n].kind, NodeKind::Return { ns, .. }
                if ns == crate::parser::capability::EXIT_BECOME)
            {
                return true;
            }
            run_children(self.ast, n, |ch| pending.push(ch));
        }
        false
    }

    pub fn tail_recurse(&mut self, sp: FnSpecId) {
        TailRecursion::new(self.ast, sp, &mut self.facts, &mut self.tail_loops).run();
    }
}
