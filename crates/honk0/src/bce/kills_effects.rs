use std::collections::BTreeSet;

use crate::ast::*;
use crate::token::{ArrayKind, TType};

use super::state::*;

impl<'a> Bce<'a> {
    pub fn with_kills_scope<R>(
        &mut self,
        ks: Option<&mut BTreeSet<i32>>,
        sh: Option<&mut BTreeSet<i32>>,
        vks: Option<&mut BTreeSet<VarDefId>>,
        rb: Option<&mut BTreeSet<i32>>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        fn save<T: Ord>(k: bool) -> Option<BTreeSet<T>> {
            k.then(BTreeSet::new)
        }
        fn ext<T: Ord>(dst: Option<&mut BTreeSet<T>>, src: Option<BTreeSet<T>>) {
            if let Some((t, s)) = dst.zip(src) {
                t.extend(s)
            }
        }
        let (saved_flow, saved_mode, saved_any) = (self.flow.clone(), self.mode, self.any_bump);
        let (s_k, s_s) = (self.ksum.take(), self.shsum.take());
        let (s_r, s_v) = (self.rbsum.take(), self.vksum.take());
        (self.ksum, self.shsum) = (save(ks.is_some()), save(sh.is_some()));
        (self.rbsum, self.vksum) = (save(rb.is_some()), save(vks.is_some()));
        (self.any_bump, self.mode) = (false, Mode::Kills);
        let res = f(self);
        ext(ks, self.ksum.take());
        ext(sh, self.shsum.take());
        ext(rb, self.rbsum.take());
        ext(vks, self.vksum.take());
        (self.flow, self.mode, self.any_bump) = (saved_flow, saved_mode, saved_any);
        (self.ksum, self.shsum, self.rbsum, self.vksum) = (s_k, s_s, s_r, s_v);
        res
    }

    pub fn bump_var(&mut self, v: VarDefId, bridge: bool) {
        self.any_bump |= self.fresh_vars.as_ref().is_none_or(|s| !s.contains(&v));
        let (old, vid) = (self.var_base(v), self.var_id(v));
        self.next_gen += 1;
        self.flow.vgen.set(vid, self.next_gen);
        self.vksum.as_mut().map(|s| s.insert(v));
        if let Some(&d) = bridge.then(|| self.mono.get(&v)).flatten() {
            let (nb, pos) = (self.var_base(v), d > 0);
            let (l, r) = if pos { (old, nb) } else { (nb, old) };
            self.add_fact_b(l, r, 0);
        }
    }

    pub fn mentioned(&self, b: Base) -> bool {
        self.flow.facts.iter().any(|f| f.l == b || f.r == b)
    }

    pub fn bump_place(&mut self, pid: i32, dir: i32, rebind: bool) {
        let rv = self.places[pid as usize].root_v;
        let not_f = |v| self.fresh_vars.as_ref().is_none_or(|s| !s.contains(&v));
        self.any_bump |= rv.is_none_or(not_f);
        let old = self.len_base(pid);
        self.next_gen += 1;
        self.flow.pgen.set(pid, self.next_gen);
        self.ksum.as_mut().map(|s| s.insert(pid));
        if rebind {
            self.rbsum.as_mut().map(|s| s.insert(pid));
        } else if dir <= 0 {
            self.shsum.as_mut().map(|s| s.insert(pid));
        }
        if dir != 0 && self.mentioned(old) {
            let (nb, pos) = (self.len_base(pid), dir > 0);
            let (l, r) = if pos { (old, nb) } else { (nb, old) };
            self.add_fact_b(l, r, 0);
        }
    }

    pub fn grow_place(&mut self, pid: i32) {
        self.bump_place(pid, 1, false);
    }

    pub fn shrink_place(&mut self, pid: i32) {
        self.bump_place(pid, -1, false);
    }

    pub fn exact_len_step(&mut self, pid: i32, delta: i64) {
        if self.mode == Mode::Kills {
            return self.bump_place(pid, if delta >= 0 { 1 } else { -1 }, false);
        }
        let old = self.len_base(pid);
        self.next_gen += 1;
        self.flow.pgen.set(pid, self.next_gen);
        let nw = self.len_base(pid);
        self.add_fact_b(nw, old, delta);
        self.add_fact_b(old, nw, Self::sat_sub(0, delta));
    }

    pub fn exact_len_is(&mut self, pid: i32, t: &Term) {
        if self.mode == Mode::Kills || !t.ok {
            return;
        }
        let lb = self.len_base(pid);
        self.add_fact_b(lb, t.b, t.off);
        self.add_fact_b(t.b, lb, Self::sat_sub(0, t.off));
        self.quot_back_term(t);
    }

    pub fn affected_by_write(
        &self,
        ppid: i32,
        recvpid: i32,
        tk: UltKind,
        tu: Option<VarDefId>,
        chainroot: Option<VarDefId>,
    ) -> bool {
        let p = &self.places[ppid as usize];
        if p.ult_kind == UltKind::Static {
            return false;
        }
        if chainroot.is_some() && p.root_v == chainroot {
            return true;
        }
        let (k, u) = if recvpid >= 0 {
            if ppid == recvpid {
                return true;
            }
            let r = &self.places[recvpid as usize];
            if let Some(hit) = self.excl_write_hits(r, p) {
                return hit;
            }
            (r.ult_kind, r.ult_v)
        } else {
            (tk, tu)
        };
        let reach_p = self.reach(p.root_v)
            || (p.ult_kind == UltKind::Owned && self.reach(p.ult_v))
            || p.ult_kind != UltKind::Owned;
        if k != UltKind::Owned {
            return reach_p;
        }
        if recvpid >= 0 {
            if p.ult_kind == UltKind::Owned && p.ult_v == u {
                return p.ref_crossed || self.places[recvpid as usize].ref_crossed;
            }
        } else if p.root_v == u || (p.ult_kind == UltKind::Owned && p.ult_v == u) {
            return true;
        }
        p.ult_kind == UltKind::Opaque && self.reach(u) && !self.handed_apart(p, u)
    }

    pub fn distinct_types(ast: &Ast, a: Option<TypeId>, b: Option<TypeId>) -> bool {
        let (Some(ta), Some(tb)) = (a, b) else {
            return false;
        };
        if ta == tb {
            return false;
        }
        let (ea, eb) = (&ast.types[ta], &ast.types[tb]);
        if std::mem::discriminant(&ea.kind) != std::mem::discriminant(&eb.kind) {
            return true;
        }
        match (&ea.kind, &eb.kind) {
            (TypeKind::PrimInt(sa), TypeKind::PrimInt(sb)) => {
                let ia = ea.ix.as_ref().map(|x| (x.arr, x.upto));
                let ib = eb.ix.as_ref().map(|x| (x.arr, x.upto));
                sa != sb || ia != ib
            }
            (TypeKind::PrimFloat { is_f32: a }, TypeKind::PrimFloat { is_f32: b }) => a != b,
            (TypeKind::Struct { st: a, .. }, TypeKind::Struct { st: b, .. }) => a != b,
            (TypeKind::Enum { en: a, .. }, TypeKind::Enum { en: b, .. }) => a != b,
            (
                TypeKind::Array { akind, sub, .. },
                TypeKind::Array {
                    akind: b, sub: sb, ..
                },
            ) => akind != b || Self::distinct_types(ast, Some(*sub), Some(*sb)),
            (TypeKind::Slice { sub: sa }, TypeKind::Slice { sub: sb })
            | (TypeKind::Ref { sub: sa, .. }, TypeKind::Ref { sub: sb, .. }) => {
                Self::distinct_types(ast, Some(*sa), Some(*sb))
            }
            _ => false,
        }
    }

    pub fn other_array(&self, i: usize, only: Option<TypeId>) -> bool {
        let arr = self.places[i].arr;
        only.is_some_and(|o| arr.is_some_and(|a| Self::distinct_types(self.ast, Some(a), Some(o))))
    }

    fn kill_places_matching(&mut self, mut pred: impl FnMut(&Self, usize) -> bool) {
        for i in 0..self.places.len() {
            if pred(self, i) {
                self.bump_place(i as i32, 0, false);
            }
        }
    }

    pub fn grow_shrink_kill(
        &mut self,
        recv: Option<NodeId>,
        dir: i32,
        exact: Option<i64>,
        alloc: bool,
    ) -> i32 {
        if let Some(r) = recv {
            self.note_storage(self.expr_target(r, false))
        }
        let (mut failidx, mut crossed) = (false, false);
        let pid = recv.map_or(-1, |r| {
            self.place_of(r, Some(&mut failidx), Some(&mut crossed), None)
        });
        let rt = recv
            .and_then(|r| self.ast.nodes[r].expr_type)
            .map(|t| self.ast.types[t].ref_sub().unwrap_or(t))
            .filter(|&t| matches!(self.ast.types[t].kind, TypeKind::Array { .. }));
        if pid < 0 && failidx && !crossed {
            if let Some(r) = recv {
                self.element_lval_kill(r)
            }
            return -1;
        }
        for i in 0..self.places.len() {
            let (p, ipid) = (&self.places[i], i as i32);
            if p.len_mut
                && (ipid == pid || !Self::distinct_types(self.ast, p.arr, rt))
                && self.affected_by_write(ipid, pid, UltKind::Opaque, None, None)
            {
                if let Some(ex) = exact.filter(|_| ipid == pid) {
                    self.exact_len_step(pid, ex);
                } else {
                    self.bump_place(ipid, dir, false);
                }
            }
        }
        if let Some(TypeKind::Array { akind, sub, .. }) = rt.map(|t| &self.ast.types[t].kind)
            && Self::holds_len(self.ast, Some(*sub), false, true, 0)
            && (alloc || (dir >= 0 && *akind == ArrayKind::Limited))
            && let Some(rcv) = recv
        {
            let (k, u) = self.chain_ult(rcv, false);
            self.element_write_kill(k, u);
        }
        pid
    }

    pub fn storage_write_kill(
        &mut self,
        tk: UltKind,
        tu: Option<VarDefId>,
        chainroot: Option<VarDefId>,
        only: Option<TypeId>,
    ) {
        self.note_storage(self.ult_target(tk, tu));
        self.kill_places_matching(|s, i| {
            !s.other_array(i, only) && s.affected_by_write(i as i32, -1, tk, tu, chainroot)
        });
    }

    pub fn slot_write_kill(&mut self, tk: UltKind, tu: Option<VarDefId>) {
        if tk != UltKind::Static {
            self.note_storage(self.ult_target(tk, tu));
            self.kill_places_matching(|s, i| {
                s.places[i].slice && s.affected_by_write(i as i32, -1, tk, tu, None)
            });
        }
    }

    pub fn rebind_kill(&mut self, root: VarDefId) {
        self.note_storage(self.owner_target(Some(root)));
        for i in 0..self.places.len() {
            if self.places[i].root_v == Some(root) {
                self.bump_place(i as i32, 0, true);
            }
        }
        let (places, le_len) = (&self.places, &self.le_len);
        let m = |&(p, _): &(i32, i64)| places[p as usize].root_v == Some(root);
        self.flow.le_stated.retain(|&id| {
            le_len
                .get(&self.var_of[id as usize])
                .is_none_or(|l| !l.iter().any(m))
        });
    }

    pub fn ref_slot_write_kill(
        &mut self,
        tk: UltKind,
        tu: Option<VarDefId>,
        chainroot: Option<VarDefId>,
    ) {
        if tk != UltKind::Static {
            self.note_storage(self.ult_target(tk, tu));
            self.kill_places_matching(|s, i| {
                s.places[i].reads_ref && s.affected_by_write(i as i32, -1, tk, tu, chainroot)
            });
        }
    }

    pub fn kill_by_call(&mut self) {
        self.storage_write_kill(UltKind::Opaque, None, None, None);
        self.opaque_int_write_kill();
    }

    pub fn kill_rendering(&mut self) {
        let op = Target {
            kind: TargetKind::Opaque,
            v: None,
        };
        self.note_storage(op);
        self.note_int(op);
        self.kill_places_matching(|_, _| true);
        let vars: Vec<_> = self.int_vars.iter().copied().collect();
        vars.into_iter().for_each(|v| self.bump_var(v, true));
    }

    pub fn owner_target(&self, v: Option<VarDefId>) -> Target {
        let Some(vid) = v else {
            return Target {
                kind: TargetKind::Opaque,
                v: None,
            };
        };
        let k = if self.ast.vardefs[vid].is_global || !self.own_vars.contains(&vid) {
            TargetKind::Var
        } else {
            TargetKind::Own
        };
        Target {
            kind: k,
            v: Some(vid),
        }
    }

    pub fn ult_target(&self, k: UltKind, u: Option<VarDefId>) -> Target {
        match k {
            UltKind::Static => Target {
                kind: TargetKind::None,
                v: None,
            },
            UltKind::Owned => self.owner_target(u),
            _ => Target {
                kind: if u.is_some() {
                    TargetKind::Class
                } else {
                    TargetKind::Opaque
                },
                v: u,
            },
        }
    }

    pub fn chain_ult(&self, n: NodeId, slot: bool) -> (UltKind, Option<VarDefId>) {
        let mut cur = n;
        loop {
            if let Some(vd) = self.ast.nodes[cur].vdef {
                return self.ult_of_w(Some(vd), slot && cur == n);
            }
            let obj = match self.ast.nodes[cur].kind {
                NodeKind::Dot { obj, .. } | NodeKind::Index { obj, .. } => obj,
                _ => return (UltKind::Opaque, None),
            };
            if (cur != n || !slot) && Self::reads_stored_ref(self.ast, cur) {
                return (UltKind::Opaque, None);
            }
            cur = obj;
        }
    }

    pub fn expr_target(&self, n: NodeId, slot: bool) -> Target {
        let (k, u) = self.chain_ult(n, slot);
        self.ult_target(k, u)
    }

    pub fn arg_target(&self, a: NodeId) -> Target {
        let none = Target {
            kind: TargetKind::None,
            v: None,
        };
        match self.ast.nodes[a].kind {
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => self.expr_target(expr, false),
            NodeKind::Ident { .. } => self.expr_target(a, false),
            NodeKind::SliceExpr { obj, .. } => self.expr_target(obj, false),
            NodeKind::ArrayLit { .. } | NodeKind::StrLit { .. } => none,
            _ => Target {
                kind: TargetKind::Opaque,
                v: None,
            },
        }
    }

    pub fn note_class_into(
        class_params: &std::collections::BTreeMap<VarDefId, Vec<i32>>,
        into: &mut BTreeSet<i32>,
        opaque: &mut bool,
        cls: VarDefId,
    ) {
        if let Some(params) = class_params.get(&cls) {
            into.extend(params);
        } else {
            *opaque = true;
        }
    }

    pub fn note_storage(&mut self, t: Target) {
        let (params, Some(eff)) = (&self.class_params, self.eff_sum.as_mut()) else {
            return;
        };
        match t.kind {
            TargetKind::Var => {
                t.v.map(|v| eff.vars.insert(v));
            }
            TargetKind::Class => {
                if let Some(c) = t.v {
                    Self::note_class_into(params, &mut eff.params, &mut eff.opaque, c);
                }
            }
            TargetKind::Opaque => eff.opaque = true,
            _ => {}
        }
    }

    pub fn note_int(&mut self, t: Target) {
        let (params, Some(eff)) = (&self.class_params, self.eff_sum.as_mut()) else {
            return;
        };
        match t.kind {
            TargetKind::Var => {
                t.v.map(|v| eff.int_vars.insert(v));
            }
            TargetKind::Class => {
                if let Some(c) = t.v {
                    Self::note_class_into(params, &mut eff.int_params, &mut eff.int_opaque, c);
                }
            }
            TargetKind::Opaque => eff.int_opaque = true,
            _ => {}
        }
    }

    pub fn kill_place_write(&mut self, recvpid: i32, only: Option<TypeId>) {
        self.kill_places_matching(|s, i| {
            !s.other_array(i, only)
                && s.affected_by_write(i as i32, recvpid, UltKind::Opaque, None, None)
        });
    }

    pub fn kill_class_write(&mut self, cls: VarDefId, only: Option<TypeId>) {
        let own = self.own_classes.contains(&cls);
        self.kill_places_matching(|s, i| {
            !s.other_array(i, only)
                && if own {
                    let p = &s.places[i];
                    p.ult_kind == UltKind::Opaque
                        || (p.ult_kind == UltKind::Owned
                            && s.owner_target(p.ult_v).kind == TargetKind::Var)
                } else {
                    s.affected_by_write(i as i32, -1, UltKind::Opaque, None, None)
                }
        });
    }

    pub fn kill_reachable_ints(&mut self) {
        let reach: Vec<_> = self
            .int_vars
            .iter()
            .copied()
            .filter(|&v| self.reach(Some(v)))
            .collect();
        reach.into_iter().for_each(|v| self.bump_var(v, true));
    }

    pub fn opaque_int_write_kill(&mut self) {
        self.note_int(Target {
            kind: TargetKind::Opaque,
            v: None,
        });
        self.kill_reachable_ints();
    }

    pub fn element_write_kill(&mut self, tk: UltKind, tu: Option<VarDefId>) {
        if tk != UltKind::Static {
            self.note_storage(self.ult_target(tk, tu));
            self.kill_places_matching(|s, i| {
                let p = &s.places[i];
                p.ref_crossed && p.in_elem && s.affected_by_write(i as i32, -1, tk, tu, None)
            });
        }
    }

    pub fn element_lval_kill(&mut self, lval: NodeId) {
        let (k, u) = self.chain_ult(lval, true);
        if k == UltKind::Opaque && u.is_none() {
            self.storage_write_kill(UltKind::Opaque, None, None, None);
        } else {
            self.element_write_kill(k, u);
        }
    }

    pub fn holds_len(ast: &Ast, t: Option<TypeId>, refs: bool, lens: bool, depth: usize) -> bool {
        let Some(tid) = t else { return true };
        if depth > 32 {
            return true;
        }
        let c = |sub| Self::holds_len(ast, sub, refs, lens, depth + 1);
        match &ast.types[tid].kind {
            TypeKind::Slice { .. } => lens,
            TypeKind::Ref { .. } => refs,
            TypeKind::Array { akind, sub, .. } => {
                (lens && *akind != ArrayKind::Fixed) || c(Some(*sub))
            }
            TypeKind::Struct { st, inst, .. } => inst.map_or_else(
                || ast.structs[*st].fields.iter().any(|f| c(f.ty)),
                |i| ast.structinsts[i].ftypes.iter().any(|&ft| c(ft)),
            ),
            TypeKind::Enum { inst, .. } => {
                inst.is_none_or(|i| ast.enuminsts[i].vftypes.iter().flatten().any(|&ft| c(ft)))
            }
            TypeKind::Variant { adt, .. } => {
                let inst = match &ast.types[*adt].kind {
                    TypeKind::Enum { inst, .. } => *inst,
                    _ => None,
                };
                inst.is_none_or(|i| ast.enuminsts[i].vftypes.iter().flatten().any(|&ft| c(ft)))
            }
            TypeKind::Generic { .. } => true,
            _ => false,
        }
    }

    pub fn holds_ref(ast: &Ast, t: Option<TypeId>) -> bool {
        Self::holds_len(ast, t, true, false, 0)
    }

    pub fn arg_slot(&self, a: NodeId, lv: NodeId) -> (UltKind, Option<VarDefId>) {
        if let Some(vd) = self.ast.nodes[lv].vdef {
            return self.ult_of_w(Some(vd), true);
        }
        if lv != a
            && self.ast.nodes[lv]
                .expr_type
                .is_some_and(|et| matches!(self.ast.types[et].kind, TypeKind::Slice { .. }))
        {
            return self.chain_ult(lv, true);
        }
        (UltKind::Opaque, None)
    }

    pub fn kill_slice_arg(&mut self, a: NodeId, lv: NodeId) -> bool {
        let t = self.ast.nodes[a].expr_type;
        let st = if Self::is_slice_ref(self.ast, t) {
            t.and_then(|tid| self.ast.types[tid].ref_sub())
        } else {
            t
        };
        let Some(sub) = st.and_then(|s| match self.ast.types[s].kind {
            TypeKind::Slice { sub } => Some(sub),
            _ => None,
        }) else {
            return false;
        };
        let k = &self.ast.nodes[lv].kind;
        if matches!(k, NodeKind::ArrayLit { .. } | NodeKind::StrLit { .. }) {
            return true;
        }
        if st != t {
            let (k, u) = self.arg_slot(a, lv);
            self.slot_write_kill(k, u);
        }
        let (lens, refs) = (
            Self::holds_len(self.ast, Some(sub), false, true, 0),
            Self::holds_ref(self.ast, Some(sub)),
        );
        if lens || refs {
            let (k, u) = self.chain_ult(lv, false);
            if lens {
                self.element_write_kill(k, u);
            }
            if refs {
                self.ref_slot_write_kill(k, u, None);
            }
        }
        true
    }

    fn unwrap_ref_arg(&self, a: NodeId) -> NodeId {
        match self.ast.nodes[a].kind {
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => expr,
            _ => a,
        }
    }

    pub fn kill_arg_storage(&mut self, a: NodeId) {
        let lv = self.unwrap_ref_arg(a);
        if !matches!(self.ast.nodes[lv].kind, NodeKind::SliceExpr { .. })
            && self.kill_slice_arg(a, lv)
        {
            return;
        }
        let t = self.arg_target(a);
        self.note_storage(t);
        let at = self.ast.nodes[lv]
            .expr_type
            .map(|id| self.ast.types[id].ref_sub().unwrap_or(id));
        let sub = at.and_then(|id| match self.ast.types[id].kind {
            TypeKind::Array { sub, .. } => Some(sub),
            _ => None,
        });
        let only = sub
            .filter(|&s| !Self::holds_len(self.ast, Some(s), true, true, 0))
            .and(at);
        match t.kind {
            TargetKind::None => {}
            TargetKind::Own | TargetKind::Var => {
                let is_sl = matches!(self.ast.nodes[lv].kind, NodeKind::SliceExpr { .. });
                let pid = if !is_sl {
                    self.place_of(lv, None, None, None)
                } else {
                    -1
                };
                if pid >= 0 {
                    self.kill_place_write(pid, only);
                } else {
                    self.storage_write_kill(UltKind::Owned, t.v, t.v, only);
                }
            }
            TargetKind::Class => {
                if let Some(cls) = t.v {
                    self.kill_class_write(cls, only);
                }
            }
            _ => self.storage_write_kill(UltKind::Opaque, None, None, only),
        }
    }

    pub fn kill_arg_int(&mut self, a: NodeId) {
        let lv = self.unwrap_ref_arg(a);
        if let Some(v) = self.ast.nodes[lv].vdef {
            let kill_int_var = |s: &mut Self, uv: VarDefId| {
                s.note_int(s.owner_target(Some(uv)));
                if s.mode == Mode::Record
                    && let Some(st) = s.cand_of(uv)
                {
                    st.ge0 = false;
                    st.le.clear();
                }
                s.bump_var(uv, true);
            };
            if Self::int_base_var(self.ast, Some(v)) {
                return kill_int_var(self, v);
            }
            if !self.ast.vardefs[v]
                .ty
                .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
            {
                return;
            }
            let (k, u) = self.ult_of_w(Some(v), false);
            if k == UltKind::Static {
                return;
            }
            if k == UltKind::Owned {
                if let Some(uv) = u.filter(|&uv| Self::int_base_var(self.ast, Some(uv))) {
                    kill_int_var(self, uv);
                }
                return;
            }
            self.note_int(self.ult_target(k, u));
            return self.kill_reachable_ints();
        }
        let t = self.expr_target(lv, false);
        if t.kind == TargetKind::Opaque || t.kind == TargetKind::Class {
            self.note_int(t);
            self.kill_reachable_ints();
        }
    }

    pub fn apply_effects(&mut self, e: &Effects, an: &[NodeId]) {
        let bad = |ps: &BTreeSet<i32>| ps.iter().any(|&j| j < 0 || j as usize >= an.len());
        if e.opaque || bad(&e.params) {
            return self.kill_by_call();
        }
        e.params
            .iter()
            .for_each(|&j| self.kill_arg_storage(an[j as usize]));
        e.vars
            .iter()
            .for_each(|&v| self.storage_write_kill(UltKind::Owned, Some(v), Some(v), None));
        if e.int_opaque || bad(&e.int_params) {
            return self.opaque_int_write_kill();
        }
        e.int_params
            .iter()
            .for_each(|&j| self.kill_arg_int(an[j as usize]));
        for &v in &e.int_vars {
            self.note_int(self.owner_target(Some(v)));
            self.bump_var(v, true);
        }
    }

    pub fn call_kills(&mut self, c: NodeId) {
        let (mut e, mut known) = (Effects::default(), false);
        if let Some(ci) = self.ast.nodes[c].call_info.as_ref() {
            known = ci.spec.is_some() || !ci.dispatch.is_empty();
            let mut check_eff = |sym| {
                self.effects
                    .get(&sym)
                    .map_or_else(|| known = false, |eff| e.merge(eff))
            };
            ci.spec
                .into_iter()
                .chain(ci.dispatch.iter().copied())
                .for_each(&mut check_eff);
            if !ci.fv_remap.is_empty() {
                let remap = |s: &mut BTreeSet<VarDefId>| {
                    *s = s
                        .iter()
                        .map(|&v| {
                            ci.fv_remap
                                .iter()
                                .find(|&&(f, _)| f == v)
                                .map_or(v, |&(_, t)| t)
                        })
                        .collect();
                };
                remap(&mut e.vars);
                remap(&mut e.int_vars);
            }
        }
        if !known {
            return self.kill_by_call();
        }
        let an: Vec<NodeId> = match &self.ast.nodes[c].kind {
            NodeKind::Call { args, trailing, .. } => args.iter().chain(trailing).copied().collect(),
            _ => Vec::new(),
        };
        self.apply_effects(&e, &an);
    }

    pub fn call_effects(&mut self, c: NodeId) {
        self.call_kills(c);
    }
}
