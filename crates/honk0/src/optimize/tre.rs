use std::collections::HashMap;

use crate::ast::*;
use crate::clone::walk::{children, run_children};
use crate::diag::Line;
use crate::optimize::state::*;
use crate::token::{IntStorage, TType};

pub use super::tre_analysis::*;

pub struct TailRecursion<'a> {
    pub ast: &'a mut Ast,
    pub sp: FnSpecId,
    pub facts: &'a mut HashMap<VarDefId, VarFacts>,
    pub tail_loops: &'a mut i32,
    pub rt: Option<TypeId>,
    pub acc: Option<VarDefId>,
    pub op: TType,
    pub comp: TType,
    pub identity: i64,
    pub tails: HashMap<NodeId, Tail>,
    pub bound: HashMap<VarDefId, NodeId>,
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
            rt: None,
            acc: None,
            op: TType::Plus,
            comp: TType::PlusEq,
            identity: 0,
            tails: HashMap::new(),
            bound: HashMap::new(),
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

    fn vardecl(&mut self, def: VarDefId, init: NodeId, is_var: bool, ln: Line) -> NodeId {
        let (names, ty) = (
            vec![self.ast.vardefs[def].name.clone()],
            self.ast.vardefs[def].ty,
        );
        let kind = NodeKind::VarDecl {
            is_var,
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
        self.ast.nodes[vd].defs = vec![def];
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
        r
    }

    fn bin(&mut self, op: TType, lhs: NodeId, rhs: NodeId, ln: Line) -> NodeId {
        let id = self.ast.new_node(NodeKind::Binary { op, lhs, rhs }, ln);
        self.ast.nodes[id].expr_type = self.rt;
        id
    }

    fn int_lit(&mut self, val: i64, is_uns: bool, ln: Line) -> NodeId {
        let kind = NodeKind::IntLit {
            val,
            attr: "".into(),
            is_uns,
        };
        let id = self.ast.new_node(kind, ln);
        self.ast.nodes[id].expr_type = self.rt;
        id
    }

    pub fn assoc_op(op: TType) -> Option<(TType, i64)> {
        assoc_op(op)
    }

    pub fn compound_base(comp: TType) -> Option<TType> {
        compound_base(comp)
    }

    pub fn self_call(&self, n: NodeId) -> Option<NodeId> {
        let info = self.ast.nodes[n].call_info.as_ref()?;
        (info.builtin < 0 && info.dispatch.is_empty() && info.spec == Some(self.sp)).then_some(n)
    }

    pub fn resz_type(ast: &Ast, ty: TypeId) -> bool {
        resz_type(ast, ty)
    }

    pub fn rebindable(&self, p: VarDefId) -> bool {
        let pv = &self.ast.vardefs[p];
        let Some(ty) = pv.ty else { return false };
        // A scalar a nested function captures is read there within this
        // activation, so the loop's current value is the one it reads.
        if pv.captured && !Optimizer::scalar_type(self.ast, Some(ty)) {
            return false;
        }
        if Optimizer::scalar_type(self.ast, Some(ty)) {
            return true;
        }
        matches!(&self.ast.types[ty].kind, TypeKind::Ref { len_storage: None, sub, .. }
            if pv.reusable == 0 && pv.ref_prov.reusable == 0 && !Self::resz_type(self.ast, *sub))
    }

    pub fn pure(&self, n: NodeId) -> bool {
        Optimizer::as_literal(self.ast, n).is_some()
            || self.ast.nodes[n].vdef.is_some_and(|v| {
                matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. })
                    && !self.ast.vardefs[v].is_global
                    && Optimizer::unwritten(self.ast, self.facts, v)
            })
    }

    fn chs(&self, n: NodeId) -> Vec<NodeId> {
        let mut v = Vec::new();
        run_children(self.ast, n, |ch| v.push(ch));
        v
    }

    pub fn collect_bound(&mut self, n: NodeId) {
        match &self.ast.nodes[n].kind {
            NodeKind::VarDecl {
                inits,
                results: false,
                ..
            } => {
                if let ([def], [init]) = (self.ast.nodes[n].defs.as_slice(), inits.as_slice()) {
                    self.bound.insert(*def, *init);
                }
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                arms.iter().filter_map(|a| a.binder).for_each(|b| {
                    self.bound.insert(b, *scrutinee);
                });
            }
            _ => {}
        }
        self.chs(n)
            .into_iter()
            .for_each(|ch| self.collect_bound(ch));
    }

    fn through(&self, t: Option<TypeId>, l: Loc, viewed: bool) -> Loc {
        let is_r = t.is_some_and(|ty| match self.ast.types[ty].kind {
            TypeKind::Ref { .. } => true,
            TypeKind::Slice { .. } => viewed,
            _ => false,
        });
        if is_r && l == Loc::HoldsOut {
            Loc::Out
        } else {
            l
        }
    }

    pub fn locate(&self, n: NodeId, viewed: bool) -> Loc {
        let node = &self.ast.nodes[n];
        let (ty, v) = (node.expr_type, viewed);
        match node.kind {
            NodeKind::NullLit => Loc::Out,
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => self.locate(expr, v),
            NodeKind::Dot { obj, .. } if node.is_field() => {
                self.through(ty, self.locate(obj, v), v)
            }
            NodeKind::Index { obj, .. } => self.through(ty, self.locate(obj, true), v),
            NodeKind::SliceExpr { obj, .. } => self.locate(obj, true),
            NodeKind::Ident { .. } => match node.vdef {
                Some(vdef) => {
                    let vd = &self.ast.vardefs[vdef];
                    let Some(ty) = vd.ty else { return Loc::Any };
                    if vd.is_global || vd.owner_spec != Some(self.sp) {
                        Loc::Out
                    } else if vd.is_param {
                        self.through(Some(ty), Loc::HoldsOut, v)
                    } else if let Some(&init) = self.bound.get(&vdef) {
                        // (A `var` never written after its binding is as a
                        // `let`; a reference `var` is written by rebinding.)
                        let fixed = match self.ast.types[ty].kind {
                            TypeKind::Ref { .. } => !self.rebound(vdef),
                            _ => Optimizer::unwritten(self.ast, self.facts, vdef),
                        };
                        if vd.is_var && !fixed {
                            Loc::Any
                        } else {
                            match self.ast.types[ty].kind {
                                TypeKind::Ref { .. } => self.locate(init, v),
                                TypeKind::Slice { .. } if v => self.locate(init, true),
                                TypeKind::Slice { .. } => Loc::Any,
                                _ => [Loc::HoldsOut, Loc::Any]
                                    [(self.locate(init, v) == Loc::Any) as usize],
                            }
                        }
                    } else {
                        Loc::Any
                    }
                }
                None => Loc::Any,
            },
            _ => Loc::Any,
        }
    }

    /// Whether the body rebinds reference variable `v` (`v .= x`).
    fn rebound(&self, v: VarDefId) -> bool {
        let Some(body) = self.ast.fnspecs[self.sp].body else {
            return true;
        };
        let mut work = vec![body];
        while let Some(n) = work.pop() {
            if let NodeKind::Assign {
                op: TType::DotAssign,
                lhs,
                ..
            } = self.ast.nodes[n].kind
                && self.ast.nodes[lhs].vdef == Some(v)
            {
                return true;
            }
            run_children(self.ast, n, |c| work.push(c));
        }
        false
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

    fn is_ref(&self, p: VarDefId) -> bool {
        self.ast.vardefs[p]
            .ty
            .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
    }

    pub fn rebinds(&self, c: NodeId, out: &mut Vec<(VarDefId, NodeId)>) -> bool {
        let (an, params) = (
            self.ast.value_arg_nodes(c),
            &self.ast.fnspecs[self.sp].params,
        );
        if an.len() != params.len() || self.abandons(c, true) {
            return false;
        }
        for (&p, &arg) in params.iter().zip(&an) {
            let (is_id, is_r) = (self.ast.nodes[arg].vdef == Some(p), self.is_ref(p));
            // (A reference or slice parameter passed on unchanged.)
            let is_view = is_r
                || self.ast.vardefs[p]
                    .ty
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Slice { .. }));
            if is_id
                && (Optimizer::unwritten(self.ast, self.facts, p)
                    || (is_view && !self.ast.vardefs[p].is_var))
            {
                continue;
            }
            if !self.rebindable(p) || (is_r && self.locate(arg, false) != Loc::Out) {
                return false;
            }
            out.push((p, arg));
        }
        true
    }

    pub fn classify(&self, v: NodeId, t: &mut Tail) -> bool {
        let ty = self.ast.nodes[v].expr_type;
        if !Optimizer::same_type(self.ast, ty, self.rt) {
            return false;
        }
        if let Some(c) = self.self_call(v) {
            *t = Tail {
                call: c,
                e: None,
                op: TType::Plus,
            };
            return true;
        }
        if let NodeKind::Binary { op, lhs, rhs } = self.ast.nodes[v].kind {
            let same = |t| Optimizer::same_type(self.ast, t, self.rt);
            if Self::assoc_op(op).is_some()
                && same(self.ast.nodes[lhs].expr_type)
                && same(self.ast.nodes[rhs].expr_type)
            {
                let e = match (self.self_call(rhs), self.self_call(lhs)) {
                    (Some(c), _) => Some((c, lhs)),
                    (_, Some(c)) if self.pure(rhs) => Some((c, rhs)),
                    _ => None,
                };
                if let Some((call, e_val)) = e {
                    *t = Tail {
                        call,
                        e: Some(e_val),
                        op,
                    };
                    return true;
                }
            }
        }
        false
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
        (nv.is_param, nv.is_var, nv.captured, nv.owner_spec) = (false, false, false, Some(self.sp));
        let id = self.ast.vardefs.len();
        self.ast.vardefs.push(nv);
        id
    }

    fn create_acc(&mut self) -> VarDefId {
        let sf = self.ast.fnspecs[self.sp].sf;
        let mut acc = VarDef::new("acc".to_string(), self.ast.functions[sf].line);
        (acc.ty, acc.is_var, acc.assigned, acc.owner_spec) = (self.rt, true, true, Some(self.sp));
        let id = self.ast.vardefs.len();
        self.ast.vardefs.push(acc);
        self.facts.entry(id).or_default().writes = 1;
        id
    }

    fn if_single_stmt(&self, n: NodeId) -> Option<(NodeId, NodeId)> {
        if let NodeKind::IfExpr {
            then_b,
            else_b: None,
            ..
        } = self.ast.nodes[n].kind
            && let NodeKind::Block {
                stmts, tail: None, ..
            } = &self.ast.nodes[then_b].kind
            && stmts.len() == 1
        {
            return Some((stmts[0], then_b));
        }
        None
    }

    pub fn acc_var_form(&mut self) {
        let Some(body) = self.ast.fnspecs[self.sp].body else {
            return;
        };
        let (stmts, tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => return,
        };
        let (Some(t), Some(&last)) = (tail, stmts.last()) else {
            return;
        };
        let Some(v) = self.ast.nodes[t].vdef else {
            return;
        };
        let vd = &self.ast.vardefs[v];
        if vd.is_global || vd.captured || self.facts.get(&v).is_some_and(|f| f.addrof != 0) {
            return;
        }
        if !Optimizer::same_type(self.ast, vd.ty, self.rt)
            || !Optimizer::same_type(self.ast, self.ast.nodes[t].expr_type, self.rt)
        {
            return;
        }
        let (target, in_then, then_id) = self
            .if_single_stmt(last)
            .map_or((last, false, 0), |(s, tb)| (s, true, tb));
        let a = &self.ast.nodes[target];
        let (op, lhs, rhs, a_ln) = match a.kind {
            NodeKind::Assign { op, lhs, rhs } if !a.pointee => (op, lhs, rhs, a.line),
            _ => return,
        };
        if self.ast.nodes[lhs].vdef != Some(v) {
            return;
        }
        let (Some(binop), Some(c)) = (Self::compound_base(op), self.self_call(rhs)) else {
            return;
        };
        if !Optimizer::same_type(self.ast, self.ast.nodes[rhs].expr_type, self.rt)
            || !self.rebinds(c, &mut Vec::new())
        {
            return;
        }
        let v_ref = self.var_ref(v, a_ln);
        let bin_node = self.bin(binop, v_ref, rhs, a_ln);
        let ret = self.ret(bin_node, a_ln);
        if in_then {
            if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[then_id].kind {
                stmts[0] = ret;
            }
        } else if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
            *stmts.last_mut().unwrap() = ret;
            *tail = None;
            self.ast.nodes[body].expr_type = Some(self.ast.void_type);
        }
    }

    pub fn step(&mut self, r: NodeId, tl: Tail) -> NodeId {
        let ln = self.ast.nodes[r].line;
        let mut stmts = Vec::new();
        if let Some(e) = tl.e {
            let target = self.var_ref(self.acc.unwrap(), ln);
            stmts.push(self.assign(self.comp, target, e, ln));
        }
        let mut rb = Vec::new();
        self.rebinds(tl.call, &mut rb);
        let mut tmps = Vec::new();
        if rb.len() > 1 {
            for &(p, val) in &rb {
                let id = self.clone_tmp_var(p);
                stmts.push(self.vardecl(id, val, false, ln));
                tmps.push(id);
            }
        }
        for (i, &(p, arg)) in rb.iter().enumerate() {
            let val = tmps.get(i).map_or(arg, |&tmp| self.var_ref(tmp, ln));
            let op = [TType::Assign, TType::DotAssign][self.is_ref(p) as usize];
            let target = self.var_ref(p, ln);
            stmts.push(self.assign(op, target, val, ln));
            self.facts.entry(p).or_default().writes += 1;
        }
        stmts.push(self.stmt(NodeKind::Continue, ln));
        self.block(stmts, ln)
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
                let mut v: Vec<_> = stmts.iter().chain(tail).copied().collect();
                for s in &mut v {
                    self.rw_slot(s);
                }
                if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[n].kind {
                    let n_s = stmts.len();
                    stmts.copy_from_slice(&v[..n_s]);
                    *tail = tail.map(|_| v[n_s]);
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
            _ => self.chs(n).into_iter().for_each(|ch| self.rw_walk(ch)),
        }
    }

    pub fn fold_returns(&mut self, n: NodeId) {
        let (node, sf) = (&self.ast.nodes[n], self.ast.fnspecs[self.sp].sf);
        let ret = match node.kind {
            NodeKind::Return { ref vals, .. } if node.target == Some(sf) && vals.len() == 1 => {
                Some((vals[0], node.line))
            }
            _ => None,
        };
        if let Some((val, ln)) = ret {
            self.fold_returns(val);
            let acc = self.var_ref(self.acc.unwrap(), ln);
            let nv = match self.ast.nodes[val].kind {
                NodeKind::IntLit { val: v, .. } if v == self.identity => acc,
                _ => self.bin(self.op, acc, val, ln),
            };
            if let NodeKind::Return { vals, .. } = &mut self.ast.nodes[n].kind {
                vals[0] = nv;
            }
            return;
        }
        self.chs(n).into_iter().for_each(|ch| self.fold_returns(ch));
    }

    pub fn diverges(ast: &Ast, n: NodeId) -> bool {
        diverges(ast, n)
    }

    pub fn applicable(&self, n: NodeId, selfcalls: &mut bool) -> bool {
        let (node, sf) = (&self.ast.nodes[n], self.ast.fnspecs[self.sp].sf);
        if matches!(&node.kind, NodeKind::Return { vals, .. } if node.target == Some(sf) && vals.len() != 1)
        {
            return false;
        }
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

    pub fn collect(&self, n: NodeId, tailok: bool, found: &mut Vec<(NodeId, Tail)>) {
        let (node, sf) = (&self.ast.nodes[n], self.ast.fnspecs[self.sp].sf);
        if tailok && node.target == Some(sf) {
            let mut tl = Tail::default();
            if let NodeKind::Return { vals, ns, .. } = &node.kind
                && ns == crate::parser::capability::EXIT_BECOME
                && matches!(vals.as_slice(), [val] if self.classify(*val, &mut tl))
            {
                found.push((n, tl));
            }
        }
        if let NodeKind::Call { callee, args, .. } = &node.kind {
            let (c, args, b) = (
                *callee,
                args.clone(),
                node.call_info.as_ref().and_then(|i| i.fv_body),
            );
            self.collect(c, tailok, found);
            args.iter().for_each(|&a| self.collect(a, tailok, found));
            if let Some(b) = b {
                self.collect(b, false, found)
            }
            return;
        }
        let is_lp = matches!(
            node.kind,
            NodeKind::While { .. } | NodeKind::LoopExpr { .. } | NodeKind::ForLoop { .. }
        );
        children(self.ast, n, |ch| self.collect(ch, tailok && !is_lp, found));
    }

    pub fn has_defer(ast: &Ast, n: NodeId) -> bool {
        !matches!(ast.nodes[n].kind, NodeKind::FnDecl(_))
            && (matches!(ast.nodes[n].kind, NodeKind::Defer(_)) || {
                let mut found = false;
                run_children(ast, n, |ch| found = found || Self::has_defer(ast, ch));
                found
            })
    }

    pub fn run(&mut self) {
        let (&[rt], Some(body)) = (
            self.ast.fnspecs[self.sp].rets.as_slice(),
            self.ast.fnspecs[self.sp].body,
        ) else {
            return;
        };
        let TypeKind::PrimInt(storage) = self.ast.types[rt].kind else {
            return;
        };
        if storage == IntStorage::Varint {
            return;
        }
        self.rt = Some(rt);
        let mut selfcalls = false;
        if Self::has_defer(self.ast, body) || !self.applicable(body, &mut selfcalls) || !selfcalls {
            return;
        }
        self.collect_bound(body);
        self.acc_var_form();

        let (tail, tail_is_val) = match self.ast.nodes[body].kind {
            NodeKind::Block { tail: Some(t), .. } => {
                let nd = &self.ast.nodes[t];
                let void = nd
                    .expr_type
                    .is_some_and(|y| matches!(self.ast.types[y].kind, TypeKind::Void));
                let if1 = matches!(nd.kind, NodeKind::IfExpr { else_b: None, .. });
                (Some(t), !void && !if1)
            }
            _ => (None, false),
        };

        let mut found = Vec::new();
        self.collect(body, true, &mut found);
        let cands: Vec<_> = found
            .into_iter()
            .filter(|&(_, tl)| self.rebinds(tl.call, &mut Vec::new()))
            .collect();

        let have_op = cands.iter().find_map(|(_, tl)| tl.e.map(|_| tl.op));
        if let Some(op) = have_op {
            self.op = op;
            if let Some((comp, ident)) = Self::assoc_op(op) {
                (self.comp, self.identity) = (comp, ident);
            }
        }
        let self_op = self.op;
        let usable = move |tl: &Tail| tl.e.is_none() || tl.op == self_op;
        if !cands.iter().any(|(_, tl)| usable(tl)) {
            return;
        }

        if let (true, Some(t)) = (tail_is_val, tail) {
            let t_line = self.ast.nodes[t].line;
            let r = self.ret(t, t_line);
            if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
                stmts.push(r);
                *tail = None;
            }
            self.ast.nodes[body].expr_type = Some(self.ast.void_type);
        }
        self.tails
            .extend(cands.into_iter().filter(|(_, tl)| usable(tl)));
        if have_op.is_some() {
            self.acc = Some(self.create_acc());
        }
        self.rw_walk(body);
        if self.acc.is_some() {
            self.fold_returns(body);
        }

        let body_ln = self.ast.nodes[body].line;
        let mut inner_stmts = match &mut self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => std::mem::take(stmts)
                .into_iter()
                .chain(tail.take())
                .collect(),
            _ => Vec::new(),
        };
        if inner_stmts.is_empty() || !Self::diverges(self.ast, *inner_stmts.last().unwrap()) {
            inner_stmts.push(self.stmt(NodeKind::Break(None), body_ln));
        }
        let inner = self.block(inner_stmts, body_ln);
        let loop_expr = self.stmt(NodeKind::LoopExpr { body: inner }, body_ln);

        let mut new_stmts = Vec::new();
        if let Some(acc) = self.acc {
            let val = crate::ast::types::wrap_storage(self.identity, storage);
            let init = self.int_lit(val, storage == IntStorage::U64 && val < 0, body_ln);
            new_stmts.push(self.vardecl(acc, init, true, body_ln));
        }
        new_stmts.push(loop_expr);
        if let NodeKind::Block { stmts, tail, .. } = &mut self.ast.nodes[body].kind {
            *stmts = new_stmts;
            *tail = None;
        }
        self.ast.nodes[body].expr_type = Some(self.ast.void_type);
        *self.tail_loops += 1;
    }
}

impl<'a> Optimizer<'a> {
    pub fn tail_recurse(&mut self, sp: FnSpecId) {
        if self.nc != 0 {
            TailRecursion::new(self.ast, sp, &mut self.facts, &mut self.tail_loops).run();
        }
    }
}
