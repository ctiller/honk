use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;
use super::{
    cap_range, cond, edge_bounds, m_in, ok_ival, ok_term, push_uniq, sadd, ssub, valid_quot_s, z,
};

macro_rules! lin {
    ($t:expr, $x:expr, $m:expr, $q:expr, $e:expr) => {
        Lin {
            tmp: $t,
            x: $x,
            m: $m,
            quot: $q,
            exact: $e,
        }
    };
}

fn scaled_bound(d: i64, xo: i64, yo: i64, m: i64, quot: bool) -> i64 {
    let c = sadd(d, ssub(xo, yo));
    if d == Bce::INF || c == Bce::INF || !(-Bce::CCAP + 1..Bce::CCAP).contains(&c) {
        Bce::INF
    } else if !quot {
        m_in(c, m).unwrap_or(Bce::INF)
    } else {
        cond(c >= 0, (c + m - 1) / m, -((-c) / m))
    }
}

impl<'a> Bce<'a> {
    #[inline]
    fn q(&self, l: Base, r: Base, c: i64) -> bool {
        self.query(l, r, c)
    }

    pub fn query(&self, l: Base, r: Base, c: i64) -> bool {
        let d = self.dist(l, r);
        d != Self::INF && d <= c
    }

    pub fn dist(&self, l: Base, r: Base) -> i64 {
        cond(l == r, 0, self.dists_from(l, &[r], false)[0])
    }

    fn term_opt(&mut self, n: NodeId) -> Option<Term> {
        let t = self.term_of(Some(n));
        t.ok.then_some(t)
    }

    fn fact(&mut self, l: Base, r: Base, c: i64) {
        self.add_fact_b(l, r, c);
    }

    fn ge_zero(&mut self, b: Base) {
        self.add_fact_b(z(), b, 0);
    }

    pub fn dists_from(&self, l: Base, to: &[Base], rev: bool) -> Vec<i64> {
        let mut nodes = vec![z(), l];
        to.iter().for_each(|&b| push_uniq(&mut nodes, b));
        self.flow.facts.iter().for_each(|f| {
            push_uniq(&mut nodes, f.l);
            push_uniq(&mut nodes, f.r);
        });
        let mut i = 0;
        while i < nodes.len() {
            let b = nodes[i];
            let (pid, _) = self.index_bound_of(&b);
            (pid >= 0).then(|| push_uniq(&mut nodes, self.len_base(pid)));
            if b.kind == BaseKind::Var {
                let v = self.var_of[b.id as usize];
                for &(p, _) in self.le_len.get(&v).into_iter().flatten() {
                    self.le_len_holds(&b, v, p)
                        .then(|| push_uniq(&mut nodes, self.len_base(p)));
                }
            }
            i += 1;
        }
        let idx = |b: &Base| nodes.iter().position(|x| x == b).map_or(-1, |p| p as i32);
        let mut edges = Vec::new();
        self.flow.facts.iter().for_each(|f| {
            let (a, b) = (idx(&f.l), idx(&f.r));
            (a >= 0 && b >= 0).then(|| edges.push((a as usize, b as usize, f.c)));
        });
        for (i, &b) in nodes.iter().enumerate() {
            let (pid, slack) = self.index_bound_of(&b);
            let vi = cond(pid >= 0, idx(&self.len_base(pid)), -1);
            (vi >= 0).then(|| edges.push((i, vi as usize, slack as i64)));
            match b.kind {
                BaseKind::Len => {
                    let c = self.places[b.id as usize].cap;
                    let hi = cond((0..Self::LEN_MAX).contains(&c), c, Self::LEN_MAX);
                    edge_bounds(&mut edges, i, 0, hi);
                }
                BaseKind::Tmp => {
                    if let Some(&(lo, hi)) = self.tmp_ival.get(&b.id) {
                        edge_bounds(&mut edges, i, ssub(0, lo), hi);
                    }
                }
                BaseKind::Var => {
                    let v = self.var_of[b.id as usize];
                    let vty = self.ast.vardefs[v].ty;
                    let s = vty
                        .and_then(|t| self.prim_int(t))
                        .filter(|&s| int_bits(s) < 64);
                    if let Some(s) = s {
                        edge_bounds(&mut edges, i, -int_range(s).0, int_range(s).1);
                    }
                    let idx_or_ge0 =
                        vty.is_some_and(|t| self.ge0(v) || self.ast.types[t].is_index_t());
                    idx_or_ge0.then(|| edges.push((0, i, 0)));
                    for &(p, c) in self.le_len.get(&v).into_iter().flatten() {
                        let vi = idx(&self.len_base(p));
                        (vi >= 0 && self.le_len_holds(&b, v, p))
                            .then(|| edges.push((i, vi as usize, c)));
                    }
                }
                _ => {}
            }
        }
        let mut dist = vec![Self::INF; nodes.len()];
        if let Some(p) = nodes.iter().position(|x| x == &l) {
            dist[p] = 0;
        }
        for _ in 0..nodes.len() {
            let mut ch = false;
            for &(ea, eb, ew) in &edges {
                let (u, v) = cond(rev, (eb, ea), (ea, eb));
                let nd = sadd(dist[u], ew);
                (dist[u] != Self::INF && nd < dist[v]).then(|| {
                    dist[v] = nd;
                    ch = true;
                });
            }
            if !ch {
                break;
            }
        }
        to.iter()
            .map(idx)
            .map(|x| cond(x >= 0, dist[x as usize], Self::INF))
            .collect()
    }

    pub fn bounds_of(&self, t: &Term) -> Ival {
        (|| {
            t.ok.then_some(())?;
            if t.b.kind == BaseKind::Zero {
                return Some(ok_ival(t.off, t.off));
            }
            let (d0, d1) = (self.dist(t.b, z()), self.dist(z(), t.b));
            let (hi, lo) = (sadd(d0, t.off), sadd(ssub(0, d1), t.off));
            Some(cond(cap_range(lo, hi), ok_ival(lo, hi), Ival::default()))
        })()
        .unwrap_or_default()
    }

    pub fn mul_in(a: i64, b: i64) -> Option<i64> {
        let in_c = |x: i64| (-Self::CCAP + 1..Self::CCAP).contains(&x);
        if a == 0 || b == 0 {
            return Some(0);
        }
        (in_c(a) && in_c(b) && a.unsigned_abs() <= (Self::CCAP as u64) / b.unsigned_abs())
            .then(|| a.checked_mul(b).filter(|&r| in_c(r)))
            .flatten()
    }

    pub fn op_type(ast: &Ast, b: NodeId) -> Option<TypeId> {
        match ast.nodes[b].kind {
            NodeKind::Binary { lhs, .. } => ast.nodes[lhs].expr_type,
            _ => None,
        }
    }

    pub fn machine_int(ast: &Ast, t: Option<TypeId>) -> bool {
        t.is_some_and(|tid| matches!(ast.types[tid].kind, TypeKind::PrimInt(s) if valid_quot_s(s)))
    }

    pub fn fits_type(ast: &Ast, t: Option<TypeId>, lo: i64, hi: i64) -> bool {
        let in_r = |s| {
            let (a, b) = int_range(s);
            lo >= a && hi <= b
        };
        Self::machine_int(ast, t)
            && match ast.types[t.unwrap()].kind {
                TypeKind::PrimInt(s) => in_r(s),
                _ => false,
            }
    }

    pub fn ival_term(&mut self, t: Option<TypeId>, lo: i64, hi: i64) -> Term {
        if !Self::fits_type(self.ast, t, lo, hi) {
            return Term::default();
        }
        let m = self.tmp_base();
        self.tmp_ival.insert(m.id, (lo, hi));
        ok_term(m, 0)
    }

    pub fn mul_term(&mut self, b: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let t = Self::op_type(self.ast, b)?;
            Self::machine_int(self.ast, Some(t)).then_some(())?;
            let (lhs, rhs, _) = self.bin_args(b)?;
            let (lt, rt) = (self.term_opt(lhs)?, self.term_opt(rhs)?);
            let c0 = |t: &Term| t.b.kind == BaseKind::Zero && t.off >= 1;
            let scale = cond(
                c0(&rt),
                Some((lt, rt.off)),
                cond(c0(&lt), Some((rt, lt.off)), None),
            );
            if let Some((x, m)) = scale {
                return Some(self.scaled_term(Some(t), x, m));
            }
            let (li, ri) = (self.bounds_of(&lt), self.bounds_of(&rt));
            (li.ok && ri.ok).then_some(())?;
            let (a, b, c, d) = (li.lo, li.hi, ri.lo, ri.hi);
            let v = [m_in(a, c)?, m_in(a, d)?, m_in(b, c)?, m_in(b, d)?];
            Some(self.ival_term(Some(t), *v.iter().min()?, *v.iter().max()?))
        })()
        .unwrap_or_default()
    }

    pub fn ival_sum_term(&mut self, b: NodeId, lt: &Term, rt: &Term) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let (li, ri) = (self.bounds_of(lt), self.bounds_of(rt));
            (li.ok && ri.ok).then_some(())?;
            let minus = self
                .bin_args(b)
                .is_some_and(|(_, _, op)| op == TType::Minus);
            let (rlo, rhi) = cond(minus, (-ri.hi, -ri.lo), (ri.lo, ri.hi));
            let (lo, hi) = (li.lo + rlo, li.hi + rhi);
            (lo >= -Self::CCAP && hi <= Self::CCAP).then_some(())?;
            let s = self.ival_term(Self::op_type(self.ast, b), lo, hi);
            s.ok.then_some(())?;
            let mut near = |x: &Term, plo: i64, phi: i64| {
                let ok = Self::small_off(plo) && Self::small_off(phi) && Self::small_off(phi - plo);
                ok.then(|| {
                    self.fact(s.b, x.b, sadd(x.off, phi));
                    self.fact(x.b, s.b, ssub(0, sadd(x.off, plo)));
                });
            };
            near(lt, rlo, rhi);
            (!minus).then(|| near(rt, li.lo, li.hi));
            Some(s)
        })()
        .unwrap_or_default()
    }

    pub fn narrow_step_term(&mut self, t: Option<TypeId>, x: &Term, d: i64) -> Term {
        (|| {
            (self.mode != Mode::Kills && self.cmp_admissible(x)).then_some(())?;
            let (lo, hi) = int_range(self.prim_int(t?)?);
            let off = sadd(x.off, d);
            (d > lo - hi - 1 && d < hi - lo + 1 && Self::small_off(off)).then_some(())?;
            let res = self.ival_term(t, lo, hi);
            res.ok.then_some(())?;
            let q_bnd = cond(d >= 0, ssub(hi, off), ssub(off, lo));
            let fits = cond(d >= 0, self.q(x.b, z(), q_bnd), self.q(z(), x.b, q_bnd));
            (d >= 0 || fits).then(|| self.fact(res.b, x.b, off));
            (d <= 0 || fits).then(|| self.fact(x.b, res.b, ssub(0, off)));
            Some(res)
        })()
        .unwrap_or_default()
    }

    pub fn tmp_b(id: i32) -> Base {
        Base {
            kind: BaseKind::Tmp,
            id,
            g: 0,
        }
    }

    pub fn lin_exact(&self, l: &Lin) -> bool {
        l.exact || (l.quot && l.x.off > 0 && self.q(z(), Self::tmp_b(l.tmp), 0))
    }

    pub fn add_lin(&mut self, l: Lin) {
        if self.flow.lins.len() >= 16 {
            let unment = |x: &Lin| !self.mentioned(Self::tmp_b(x.tmp));
            let pos = self.flow.lins.iter().position(unment).unwrap_or(0);
            self.flow.lins.remove(pos);
        }
        self.flow.lins.push(l);
    }

    pub fn lin_relate_lin(&mut self, mut l: Lin) {
        let (mut to, mut who) = (Vec::new(), Vec::new());
        if self.lin_exact(&l) {
            l.exact = true;
            for (i, e) in self.flow.lins.iter().enumerate() {
                let m_lin = e.m == l.m && e.quot == l.quot && self.lin_exact(e);
                if m_lin && self.mentioned(Self::tmp_b(e.tmp)) {
                    to.push(e.x.b);
                    who.push(i);
                }
            }
        }
        if !to.is_empty() {
            let fwd = self.dists_from(l.x.b, &to, false);
            let bwd = self.dists_from(l.x.b, &to, true);
            for (k, &idx) in who.iter().enumerate() {
                let (et, ex) = (self.flow.lins[idx].tmp, self.flow.lins[idx].x.off);
                let c1 = scaled_bound(fwd[k], l.x.off, ex, l.m, l.quot);
                (c1 != Self::INF).then(|| self.fact(Self::tmp_b(l.tmp), Self::tmp_b(et), c1));
                let c2 = scaled_bound(bwd[k], ex, l.x.off, l.m, l.quot);
                (c2 != Self::INF).then(|| self.fact(Self::tmp_b(et), Self::tmp_b(l.tmp), c2));
            }
        }
        self.add_lin(l);
    }

    pub fn scaled_term(&mut self, t: Option<TypeId>, x: Term, m: i64) -> Term {
        (|| {
            let xi = self.bounds_of(&x);
            let (lo, hi) = (m_in(xi.lo, m)?, m_in(xi.hi, m)?);
            (xi.ok && Self::fits_type(self.ast, t, lo, hi)).then_some(())?;
            let early = cond(
                x.b.kind == BaseKind::Zero,
                Some(self.ival_term(t, lo, hi)),
                cond(m == 1, Some(x), None),
            );
            if let Some(res) = early {
                return Some(res);
            }
            for e in &self.flow.lins {
                if !e.quot && e.m == m && e.x.b == x.b {
                    let d = m_in(x.off - e.x.off, m).filter(|&d| Self::small_off(d));
                    if let Some(d) = d {
                        return Some(ok_term(Self::tmp_b(e.tmp), d));
                    }
                }
            }
            let r = self.ival_term(t, lo, hi);
            (xi.lo >= 0).then(|| self.fact(x.b, r.b, ssub(0, x.off)));
            self.lin_relate_lin(lin!(r.b.id, x, m, false, true));
            Some(r)
        })()
        .unwrap_or_default()
    }

    pub fn shl_term(&mut self, b: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let t = Self::op_type(self.ast, b)?;
            let s = self.prim_int(t).filter(|&s| valid_quot_s(s))?;
            let (lhs, rhs, _) = self.bin_args(b)?;
            let kt = self.term_opt(rhs)?;
            (kt.b.kind == BaseKind::Zero).then_some(())?;
            let k = kt.off & (int_bits(s) as i64 - 1);
            (k < 60).then_some(())?;
            let xt = self.term_opt(lhs)?;
            Some(self.scaled_term(Some(t), xt, 1i64 << k))
        })()
        .unwrap_or_default()
    }

    pub fn quot_back_term(&mut self, t: &Term) {
        (|| {
            (t.ok && self.mode != Mode::Kills && t.b.kind == BaseKind::Tmp).then_some(())?;
            let l = self
                .flow
                .lins
                .iter()
                .copied()
                .find(|l| l.tmp == t.b.id && l.quot && self.lin_exact(l))?;
            let (x, m, up, dn) = (l.x, l.m, self.dist(t.b, z()), self.dist(z(), t.b));
            if (-Self::CCAP + 1..Self::CCAP).contains(&up)
                && let Some(v) = m_in(sadd(up, 1), m)
            {
                self.fact(x.b, z(), ssub(v - 1, x.off))
            }
            if (-Self::CCAP + 1..Self::CCAP).contains(&dn)
                && let Some(v) = m_in(ssub(0, dn), m)
            {
                self.fact(z(), x.b, ssub(x.off, v))
            }
            Some(())
        })();
    }

    pub fn quot_term_node(&mut self, b: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let tid = Self::op_type(self.ast, b)?;
            let s = self.prim_int(tid).filter(|&s| valid_quot_s(s))?;
            let (lhs, rhs, op) = self.bin_args(b)?;
            let shift = op == TType::Shr;
            let xt = self.term_opt(lhs)?;
            let nonneg = self.no_wrap(&xt, s) && self.q(z(), xt.b, xt.off);
            let kt = self.term_of(Some(rhs));
            if !kt.ok || kt.b.kind != BaseKind::Zero {
                let kt_ok = kt.ok && self.no_wrap(&kt, s) && self.q(z(), kt.b, kt.off);
                (nonneg && (shift || kt_ok)).then_some(())?;
                let q = self.tmp_base();
                self.ge_zero(q);
                self.fact(q, xt.b, xt.off);
                return Some(ok_term(q, 0));
            }
            let k = cond(shift, kt.off & (int_bits(s) as i64 - 1), kt.off);
            let id_k = cond(shift, 0, 1);
            let bad_k = (!shift && k < 1) || k >= 60;
            if bad_k || k == id_k {
                return cond(k == id_k, Some(xt), None);
            }
            let iv = self.bounds_of(&xt);
            let bounded = iv.ok && (shift || iv.lo >= 0);
            let m = cond(shift, 1i64 << k, k);
            let lin_case =
                (2..Self::CCAP).contains(&m) && xt.b.kind != BaseKind::Zero && (shift || nonneg);
            (nonneg || bounded || lin_case).then_some(())?;
            let exact = cond(shift, self.no_wrap(&xt, s), nonneg);
            if lin_case {
                for e in &self.flow.lins {
                    if !e.quot || e.m != m || e.x.b != xt.b {
                        continue;
                    }
                    let d = xt.off - e.x.off;
                    if d == 0 || (exact && self.lin_exact(e) && d % m == 0) {
                        return Some(ok_term(Self::tmp_b(e.tmp), d / m));
                    }
                }
            }
            let q = self.tmp_base();
            let iv_k = cond(shift, (iv.lo >> k, iv.hi >> k), (iv.lo / k, iv.hi / k));
            bounded.then(|| self.tmp_ival.insert(q.id, iv_k));
            if nonneg {
                self.ge_zero(q);
                let off_sub = (shift || k >= 2) && self.q(z(), xt.b, ssub(xt.off, 1));
                self.fact(q, xt.b, cond(off_sub, ssub(xt.off, 1), xt.off));
            }
            if lin_case {
                self.lin_relate_lin(lin!(q.id, xt, m, true, exact));
            }
            Some(ok_term(q, 0))
        })()
        .unwrap_or_default()
    }

    pub fn len_term_of(&mut self, obj: NodeId) -> Term {
        let t = self.ast.nodes[obj]
            .expr_type
            .map(|t| self.ast.types[t].ref_sub().unwrap_or(t));
        let arr_sz = t.and_then(|t| match self.ast.types[t].kind {
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                size,
                ..
            } => (size >= 0).then_some(size),
            _ => None,
        });
        if let Some(sz) = arr_sz {
            return ok_term(z(), sz);
        }
        let pid = self.place_of(obj, None, None, None);
        cond(pid >= 0, ok_term(self.len_base(pid), 0), Term::default())
    }

    pub fn type_range_term(&mut self, n: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let t = self.ast.nodes[n].expr_type?;
            let s = self.prim_int(t)?;
            (s != IntStorage::Varint && int_bits(s) < 64).then_some(())?;
            Some(self.ival_term(Some(t), int_range(s).0, int_range(s).1))
        })()
        .unwrap_or_default()
    }

    pub fn block_value_term(&mut self, b: NodeId, sf: Option<FnId>) -> Term {
        (|| {
            let (stmts, tail) = match &self.ast.nodes[b].kind {
                NodeKind::Block { stmts, tail, .. } => (stmts.as_slice(), *tail),
                _ => return None,
            };
            let is_ret = |n: NodeId| matches!(self.ast.nodes[n].kind, NodeKind::Return { .. });
            if let Some(sf_id) = sf {
                let last = (tail.is_none() && stmts.last().copied().is_some_and(is_ret))
                    .then(|| *stmts.last().unwrap());
                let ret = |n| crate::clone::walk::returns_to(self.ast, n, sf_id);
                let bad = stmts.iter().any(|&s| Some(s) != last && ret(s)) || tail.is_some_and(ret);
                (!bad).then_some(())?;
                let arg_ret = |l: NodeId| match &self.ast.nodes[l].kind {
                    NodeKind::Return { vals, .. } => vals.iter().copied().any(ret),
                    _ => false,
                };
                (!last.is_some_and(arg_ret)).then_some(())?;
            }
            let defers = stmts
                .iter()
                .any(|&s| matches!(self.ast.nodes[s].kind, NodeKind::Defer(_)));
            (!defers).then_some(())?;
            if let Some(t_id) = tail {
                return Some(self.term_of(Some(t_id)));
            }
            let (last_kind, tgt) = stmts
                .last()
                .map(|&l| (&self.ast.nodes[l].kind, self.ast.nodes[l].target))?;
            match last_kind {
                NodeKind::Return { vals, .. } if tgt == sf && sf.is_some() && vals.len() == 1 => {
                    Some(self.term_of(Some(vals[0])))
                }
                _ => None,
            }
        })()
        .unwrap_or_default()
    }

    pub fn derived(&mut self, n: NodeId, f: impl FnOnce(&mut Self) -> Term) -> Term {
        if self.mode != Mode::Kills {
            match self.derived.get(&n).copied() {
                Some((t, g)) if g == self.next_gen => t,
                _ => {
                    let t = f(self);
                    self.derived.insert(n, (t, self.next_gen));
                    t
                }
            }
        } else {
            Default::default()
        }
    }

    pub fn ranged_op_term(&mut self, b: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let s = self.prim_int(Self::op_type(self.ast, b)?)?;
            (s != IntStorage::Varint).then_some(())?;
            let (lhs, rhs, op) = self.bin_args(b)?;
            let rt = self.term_opt(rhs)?;
            let m = self.tmp_base();
            let pos = self.q(z(), rt.b, rt.off);
            if op == TType::Mod {
                if is_unsigned(s) || self.non_neg(lhs) {
                    self.ge_zero(m);
                }
                let c = cond(pos, rt.off - 1, ssub(-rt.off, 1));
                let target = cond(pos, rt.b, z());
                (pos || (rt.b.kind == BaseKind::Zero && rt.off < 0))
                    .then(|| self.fact(m, target, c));
            } else if self.cmp_admissible(&rt) && pos {
                self.ge_zero(m);
                self.fact(m, rt.b, rt.off);
            }
            Some(ok_term(m, 0))
        })()
        .unwrap_or_default()
    }

    pub fn non_neg(&mut self, n: NodeId) -> bool {
        let t = self.term_of(Some(n));
        if t.ok && self.cmp_admissible(&t) && self.q(z(), t.b, t.off) {
            return true;
        }
        (|| {
            let (lhs, rhs, op) = self.bin_args(n)?;
            let ok_op = op == TType::Minus && !self.effectful_terms.contains(&n);
            (ok_op && Self::machine_int(self.ast, Self::op_type(self.ast, n))).then_some(())?;
            let (lt, rt) = (self.term_opt(lhs)?, self.term_opt(rhs)?);
            let le = self.q(rt.b, lt.b, ssub(lt.off, rt.off));
            let both_adm = self.cmp_admissible(&lt) && self.cmp_admissible(&rt);
            (both_adm && self.q(z(), rt.b, rt.off) && le).then_some(true)
        })()
        .unwrap_or(false)
    }

    pub fn judge_unsigned(&mut self, b: NodeId) {
        (|| {
            (self.mode == Mode::Judge && !self.effectful_terms.contains(&b)).then_some(())?;
            let s = self.prim_int(Self::op_type(self.ast, b)?)?;
            (s != IntStorage::Varint && !is_unsigned(s)).then_some(())?;
            let (lhs, rhs, op) = self.bin_args(b)?;
            self.non_neg(lhs).then_some(())?;
            let rhs_term = (op != TType::Shr).then(|| self.term_opt(rhs)).flatten();
            let bad_rhs = rhs_term
                .is_some_and(|rt| !self.cmp_admissible(&rt) || !self.q(z(), rt.b, ssub(rt.off, 1)));
            (!bad_rhs).then_some(())?;
            self.ast.nodes[b].nonneg = true;
            Some(())
        })();
    }

    pub fn cast_term(&mut self, ac: NodeId) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let (expr, ty) = match self.ast.nodes[ac].kind {
                NodeKind::AsCast { expr, ty, .. } => {
                    (expr, self.ast.nodes[ac].to_type.unwrap_or(ty))
                }
                _ => return None,
            };
            let r = |t| match self.prim_int(t?) {
                Some(s) if s != IntStorage::Varint => Some(int_range(s)),
                _ => None,
            };
            let ((slo, shi), (tlo, thi)) = (r(self.ast.nodes[expr].expr_type)?, r(Some(ty))?);
            let ct = self.term_opt(expr)?;
            let ok1 = slo >= tlo || self.q(z(), ct.b, ssub(ct.off, tlo));
            let ok2 = shi <= thi || self.q(ct.b, z(), ssub(thi, ct.off));
            (ok1 && ok2).then_some(ct)
        })()
        .unwrap_or_default()
    }

    pub fn cmp_admissible(&self, t: &Term) -> bool {
        let is_base = matches!(t.b.kind, BaseKind::Zero | BaseKind::Len);
        t.ok && (is_base || t.off == 0 || self.no_wrap(t, IntStorage::I64))
    }

    pub fn no_wrap(&self, t: &Term, s: IntStorage) -> bool {
        if !t.ok || t.off == 0 || t.b.kind == BaseKind::Zero {
            return t.ok;
        }
        let (lo, hi) = int_range(s);
        let (c_lo, c_hi) = (lo.max(1 - Self::CCAP), hi.min(Self::CCAP - 1));
        cond(
            t.off > 0,
            self.q(t.b, z(), ssub(c_hi, t.off)),
            self.q(z(), t.b, ssub(t.off, c_lo)),
        )
    }

    // A bounded result term says nothing about whether computing that result
    // overflowed. Check the operands before suppressing the runtime check.
    pub fn arithmetic_fits(&mut self, lhs: NodeId, rhs: NodeId, op: TType, s: IntStorage) -> bool {
        let left = self.term_of(Some(lhs));
        let right = self.term_of(Some(rhs));
        let (a, b) = (self.bounds_of(&left), self.bounds_of(&right));
        if !a.ok || !b.ok {
            return false;
        }
        let (lo, hi) = int_range(s);
        for x in [a.lo, a.hi] {
            for y in [b.lo, b.hi] {
                let value = match op {
                    TType::Plus => x.checked_add(y),
                    TType::Minus => x.checked_sub(y),
                    TType::Mul => x.checked_mul(y),
                    _ => None,
                };
                if !value.is_some_and(|v| v >= lo && v <= hi) {
                    return false;
                }
            }
        }
        true
    }

    pub fn le_len_holds(&self, vb: &Base, v: VarDefId, pid: i32) -> bool {
        let stated =
            |&vid| *vb == self.var_base_for(v) && self.flow.le_stated.binary_search(&vid).is_ok();
        !self.rebound.contains(&pid) || self.var_id.get(&v).is_some_and(stated)
    }

    pub fn int_base_var(ast: &Ast, v: Option<VarDefId>) -> bool {
        v.and_then(|id| ast.vardefs[id].ty)
            .is_some_and(|t| Self::machine_int(ast, Some(t)) || ast.types[t].is_index_t())
    }

    fn add_term(&mut self, nid: NodeId, op: TType, lhs: NodeId, rhs: NodeId) -> Term {
        (|| {
            let t = Self::op_type(self.ast, nid)?;
            Self::machine_int(self.ast, Some(t)).then_some(())?;
            let (mut lt, mut rt) = (self.term_opt(lhs)?, self.term_opt(rhs)?);
            if op == TType::Plus && lt.b.kind == BaseKind::Zero {
                std::mem::swap(&mut lt, &mut rt);
            }
            if rt.b.kind != BaseKind::Zero {
                return Some(self.derived(nid, |s| s.ival_sum_term(nid, &lt, &rt)));
            }
            if self.prim_int(t)? != IntStorage::I64 {
                let d = cond(op == TType::Plus, rt.off, ssub(0, rt.off));
                return Some(self.derived(nid, |s| s.narrow_step_term(Some(t), &lt, d)));
            }
            let off = cond(
                op == TType::Plus,
                sadd(lt.off, rt.off),
                ssub(lt.off, rt.off),
            );
            let ok = off != Self::INF && (lt.b.kind == BaseKind::Zero || Self::small_off(off));
            ok.then(|| ok_term(lt.b, off))
        })()
        .unwrap_or_default()
    }

    pub fn term_of(&mut self, n: Option<NodeId>) -> Term {
        let Some(nid) = n else { return Term::default() };
        if self.effectful_terms.contains(&nid) {
            return Term::default();
        }
        let et = self.ast.nodes[nid].expr_type;
        let is_ix = et.is_some_and(|t| self.ast.types[t].is_index_t());
        let d_ix = |s: &mut Self| cond(is_ix, s.index_type_term(et), Term::default());
        let m_idx = self.ast.nodes[nid].member;
        match self.ast.nodes[nid].kind {
            NodeKind::IntLit {
                val, is_uns: false, ..
            } if (-Self::CCAP..Self::CCAP).contains(&val) => ok_term(z(), val),
            NodeKind::Ident { .. } => match self.ast.nodes[nid].vdef {
                Some(v) if Self::int_base_var(self.ast, Some(v)) => ok_term(self.var_base(v), 0),
                _ => Term::default(),
            },
            NodeKind::Dot { obj, .. } if m_idx == BuiltinKind::Len as i32 => self.len_term_of(obj),
            NodeKind::Binary { op, lhs, rhs } => match op {
                TType::Plus | TType::Minus => self.add_term(nid, op, lhs, rhs),
                TType::Mul => self.derived(nid, |s| s.mul_term(nid)),
                TType::Shl => self.derived(nid, |s| s.shl_term(nid)),
                TType::Mod | TType::BitAnd => self.derived(nid, |s| s.ranged_op_term(nid)),
                TType::Div | TType::Shr => self.derived(nid, |s| s.quot_term_node(nid)),
                _ => self.derived(nid, d_ix),
            },
            NodeKind::AsCast { ty, .. } => self.derived(nid, |s| {
                let t = s.cast_term(nid);
                cond(t.ok, t, s.index_type_term(Some(ty)))
            }),
            NodeKind::InlineBlock { .. } | NodeKind::Block { .. } => {
                let t = match self.ast.nodes[nid].kind {
                    NodeKind::InlineBlock { sf, body, .. } => self.block_value_term(body, Some(sf)),
                    _ => self.block_value_term(nid, None),
                };
                cond(t.ok, t, self.derived(nid, d_ix))
            }
            NodeKind::Index { .. } | NodeKind::Dot { .. } | NodeKind::Call { .. } => {
                let f = |s: &mut Self| cond(is_ix, s.index_type_term(et), s.type_range_term(nid));
                self.derived(nid, f)
            }
            NodeKind::IfExpr { .. } if !is_ix => {
                let d = self.derived.get(&nid).copied();
                cond(
                    self.mode != Mode::Kills && d.is_some_and(|(_, g)| g == self.next_gen),
                    d.map(|(t, _)| t).unwrap_or_default(),
                    Term::default(),
                )
            }
            _ => self.derived(nid, d_ix),
        }
    }
}
