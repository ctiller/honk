use crate::ast::types::int_range;
use crate::ast::*;
use crate::token::TType;

use super::state::*;

fn is_non_fixed(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| match &ast.types[t].kind {
        TypeKind::Array { akind, .. } => *akind != ArrayKind::Fixed,
        _ => false,
    })
}

fn is_slice(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Slice { .. }))
}

fn is_prim_int(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::PrimInt(_)))
}

impl<'a> Bce<'a> {
    pub fn len_trackable(&self, mut t: Option<TypeId>) -> bool {
        if let Some(sub) = t.and_then(|id| self.ast.types[id].ref_sub()) {
            t = Some(sub);
        }
        is_slice(self.ast, t) || is_non_fixed(self.ast, t)
    }

    pub fn build_iface(&mut self, sp: FnSpecId) -> Iface {
        if let Some(iface) = self.ifaces.get(&sp) {
            return iface.clone();
        }
        let mut f = Iface {
            bases: vec![(false, -1)],
        };
        for (j, &p) in self.ast.fnspecs[sp].params.iter().enumerate() {
            if Self::int_base_var(self.ast, Some(p)) {
                f.bases.push((false, j as i32));
            } else if self.len_trackable(self.ast.vardefs[p].ty) {
                f.bases.push((true, j as i32));
            }
        }
        self.ifaces.insert(sp, f.clone());
        f
    }

    pub fn bound_len_of(&mut self, mut init: NodeId) -> Term {
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
            ..
        } = self.ast.nodes[init].kind
        {
            init = expr;
        }
        if !matches!(
            self.ast.nodes[init].kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. }
        ) {
            return Term::default();
        }
        if matches!(self.ast.nodes[init].kind, NodeKind::Dot { .. })
            && is_slice(self.ast, self.ast.nodes[init].expr_type)
            && is_non_fixed(self.ast, Self::field_type_of(self.ast, init))
        {
            let pid = self.place_of(init, None, None, None);
            return if pid >= 0 {
                Term {
                    ok: true,
                    b: self.len_base(pid),
                    off: 0,
                }
            } else {
                Term::default()
            };
        }
        self.len_term_of(init)
    }

    pub fn arg_len_term(&mut self, mut a: NodeId, slen: Term) -> Term {
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
            ..
        } = self.ast.nodes[a].kind
        {
            a = expr;
        }
        if matches!(self.ast.nodes[a].kind, NodeKind::SliceExpr { .. }) {
            return slen;
        }
        let t = self.fresh_len_of(a);
        if t.ok { t } else { self.len_term_of(a) }
    }

    pub fn record_call_site(
        &mut self,
        c: NodeId,
        an: &[NodeId],
        ints: &[Term],
        slens: &[Term],
        moved: bool,
    ) {
        let mut targets = Vec::new();
        if let Some(ci) = &self.ast.nodes[c].call_info {
            targets.extend(ci.spec);
            targets.extend(&ci.dispatch);
        }

        for sp in targets {
            let entry = self.sites.entry(sp).or_default();
            entry.seen += 1;
            if !entry.viable {
                continue;
            }
            let bases = self.build_iface(sp).bases;
            let n = bases.len();
            if n <= 1 || an.len() < self.ast.fnspecs[sp].params.len() {
                self.sites.get_mut(&sp).unwrap().viable = false;
                continue;
            }
            let entry = self.sites.get_mut(&sp).unwrap();
            if entry.c.is_empty() {
                entry.c.resize(n * n, i64::MIN);
            }

            let mut terms = Vec::with_capacity(n);
            terms.push(Term {
                ok: true,
                b: Self::zero(),
                off: 0,
            });
            for &(is_len, j) in &bases[1..] {
                let idx = j as usize;
                let t = if !is_len {
                    ints[idx]
                } else if moved {
                    Term::default()
                } else {
                    self.arg_len_term(an[idx], slens[idx])
                };
                terms.push(t);
            }

            let mut any_finite = false;
            for x in 0..n {
                let (mut to, mut ys) = (Vec::new(), Vec::new());
                if terms[x].ok {
                    for (y, ty) in terms.iter().enumerate().take(n) {
                        if y != x && ty.ok {
                            to.push(ty.b);
                            ys.push(y);
                        }
                    }
                }
                let d = if to.is_empty() {
                    Vec::new()
                } else {
                    self.dists_from(terms[x].b, &to, false)
                };
                let entry = self.sites.get_mut(&sp).unwrap();
                for y in 0..n {
                    if y == x {
                        continue;
                    }
                    let mut cv = Self::INF;
                    if let Some(pos) = ys.iter().position(|&item| item == y)
                        && d[pos] != Self::INF
                    {
                        cv = Self::sat_add(d[pos], terms[x].off - terms[y].off);
                    }
                    let cell = &mut entry.c[x * n + y];
                    *cell = (*cell).max(cv);
                    if *cell != Self::INF {
                        any_finite = true;
                    }
                }
            }
            if !any_finite {
                self.sites.get_mut(&sp).unwrap().viable = false;
            }
        }
    }

    pub fn apply_site_facts(&mut self, sp: FnSpecId) {
        if self.opaque_sites.contains(&sp) {
            return;
        }
        let (viable, seen, sc) = match self.sites.get(&sp) {
            Some(s) => (s.viable, s.seen, s.c.clone()),
            None => return,
        };
        let n_sites = match self.nsites.get(&sp) {
            Some(&n) => n,
            None => return,
        };
        if !viable || seen == 0 || seen != n_sites {
            return;
        }
        let bases = self.build_iface(sp).bases;
        let n = bases.len();
        let mut bs = vec![Self::zero(); n];
        let mut ok = vec![true; n];
        for (k, &(is_len, j)) in bases.iter().enumerate().skip(1) {
            let p = self.ast.fnspecs[sp].params[j as usize];
            if is_len {
                let pid = self.place_of_var(Some(p));
                ok[k] = pid >= 0;
                if pid >= 0 {
                    bs[k] = self.len_base(pid);
                }
            } else {
                bs[k] = self.var_base(p);
            }
        }
        for x in 0..n {
            for y in 0..n {
                let cv = sc[x * n + y];
                if x != y && ok[x] && ok[y] && cv != Self::INF && cv != i64::MIN {
                    self.add_fact_b(bs[x], bs[y], cv);
                }
            }
        }
    }

    pub fn record_shift(&mut self, v: VarDefId, c: i64) {
        let (lo, hi) = int_range(self.var_storage(v));
        let (vb, z) = (self.var_base(v), Self::zero());
        if c > 0 {
            let nw = self.query(vb, z, Self::sat_sub(hi, c));
            let keep = self.cands.get(&v).map(|cp| {
                cp.le
                    .iter()
                    .copied()
                    .filter(|&(p, b)| self.query(vb, self.len_base(p), Self::sat_sub(b, c)))
                    .collect::<Vec<_>>()
            });
            if let Some(cp) = self.cand_of(v) {
                cp.wrap_free = cp.wrap_free && nw;
                cp.ge0 = cp.ge0 && nw;
                if let Some(k) = keep {
                    cp.le = k;
                }
            }
        } else if c < 0 {
            let nw = self.query(z, vb, Self::sat_sub(c, lo));
            let ge0 = self.query(z, vb, c);
            if let Some(cp) = self.cand_of(v) {
                cp.wrap_free = cp.wrap_free && nw;
                cp.ge0 = cp.ge0 && ge0;
                if !nw {
                    cp.le.clear();
                }
            }
        }
    }

    pub fn record_set(&mut self, v: VarDefId, t: Term, isdecl: bool) {
        let exact = self.no_wrap(&t, self.var_storage(v));
        let decl_seen = self.cands.get(&v).is_some_and(|c| c.decl_seen);
        let mut new_le = Vec::new();
        if isdecl && !decl_seen {
            for (p, _) in self.cands.get(&v).map_or(Vec::new(), |c| c.le.clone()) {
                let d = if exact {
                    self.dist(t.b, self.len_base(p))
                } else {
                    Self::INF
                };
                if d != Self::INF {
                    let need = Self::sat_add(d, t.off);
                    if Self::small_off(need) {
                        new_le.push((p, need.max(0)));
                        if need < 0 {
                            new_le.push((p, -1));
                        }
                    }
                }
            }
        }
        let q_ge0 = exact && self.query(Self::zero(), t.b, t.off);
        let keep = self.cands.get(&v).map(|cp| {
            let target = if isdecl && !decl_seen {
                &new_le
            } else {
                &cp.le
            };
            target
                .iter()
                .copied()
                .filter(|&(p, b)| {
                    exact && self.query(t.b, self.len_base(p), Self::sat_sub(b, t.off))
                })
                .collect::<Vec<_>>()
        });
        if let Some(cp) = self.cand_of(v) {
            if isdecl {
                cp.le = new_le;
                cp.decl_seen = true;
            }
            cp.ge0 = cp.ge0 && q_ge0;
            if let Some(k) = keep {
                cp.le = k;
            }
        }
    }

    pub fn record_set_dir(&mut self, v: VarDefId, t: Term) {
        let exact = t.ok && self.no_wrap(&t, self.var_storage(v));
        let vb = self.var_base(v);
        let q_dec = exact && self.query(t.b, vb, Self::sat_sub(0, t.off));
        let q_inc = exact && self.query(vb, t.b, t.off);
        if let Some(cp) = self.cand_of(v) {
            cp.set_dec = cp.set_dec && q_dec;
            cp.set_inc = cp.set_inc && q_inc;
        }
    }

    pub fn materialize(&mut self, v: VarDefId) {
        if self.mode != Mode::Judge {
            return;
        }
        let vb = self.var_base(v);
        if self.ge0(v) {
            self.add_fact_b(Self::zero(), vb, 0);
        }
        for (pid, c) in self.le_len.get(&v).cloned().unwrap_or_default() {
            if self.le_len_holds(&vb, v, pid) {
                self.add_fact_b(vb, self.len_base(pid), c);
            }
        }
    }

    pub fn shift_core(&mut self, v: VarDefId, c: i64) -> bool {
        if !Self::small_off(c) {
            self.bump_var(v, false);
            return false;
        }
        let (lo, hi) = int_range(self.var_storage(v));
        let vb = self.var_base(v);
        let ok = if c > 0 {
            self.query(vb, Self::zero(), Self::sat_sub(hi, c))
        } else {
            self.query(Self::zero(), vb, Self::sat_sub(c, lo))
        };
        if !ok {
            self.bump_var(v, true);
            return false;
        }
        self.materialize(v);
        self.next_gen += 1;
        let vb = self.var_base(v);
        for f in &mut self.flow.facts {
            let (l, r) = (f.l == vb, f.r == vb);
            if l != r {
                f.c = Self::sat_add(f.c, if l { c } else { -c });
            }
        }
        for l in &mut self.flow.lins {
            if l.x.b == vb {
                l.x.off = Self::sat_sub(l.x.off, c);
            }
        }
        self.flow.lins.retain(|l| Self::small_off(l.x.off));
        true
    }

    pub fn shift_write(&mut self, v: VarDefId, c: i64) -> bool {
        let target = self.owner_target(Some(v));
        self.note_int(target);
        if self.mode == Mode::Record {
            self.record_shift(v, c);
        }
        if self.mode == Mode::Kills {
            self.bump_var(v, true);
            return false;
        }
        if c != 0 {
            return self.shift_core(v, c);
        }
        true
    }

    pub fn shift_var(&mut self, v: VarDefId, c: i64) -> bool {
        self.shift_write(v, c)
    }

    pub fn set_write(&mut self, v: VarDefId, rhs: Option<NodeId>, isdecl: bool) {
        let target = self.owner_target(Some(v));
        self.note_int(target);
        // What a nested function shares is judged by the invariants the
        // functions together keep (`gge0`), not by the value one write left.
        let shared = self.ast.vardefs[v].captured;
        let t = if self.mode == Mode::Kills || shared {
            Term::default()
        } else {
            self.term_of(rhs)
        };
        let vb = self.var_base(v);
        if self.mode == Mode::Record {
            if t.ok && t.b == vb {
                self.record_shift(v, t.off);
            } else {
                self.record_set(v, t, isdecl);
            }
            if !isdecl {
                self.record_set_dir(v, t);
            }
        }
        if self.mode == Mode::Kills {
            self.bump_var(v, !isdecl);
            return;
        }
        if t.ok && t.b == vb {
            self.shift_core(v, t.off);
            return;
        }
        self.bump_var(v, !isdecl);
        if self.no_wrap(&t, self.var_storage(v)) {
            let nb = self.var_base(v);
            self.add_fact_b(nb, t.b, t.off);
            self.add_fact_b(t.b, nb, Self::sat_sub(0, t.off));
        }
        if self.mode == Mode::Judge {
            self.state_le_len(v);
        }
    }

    pub fn set_var(&mut self, v: VarDefId, rhs: NodeId, isdecl: bool) {
        self.set_write(v, Some(rhs), isdecl);
    }

    pub fn state_le_len(&mut self, v: VarDefId) {
        let Some(bounds) = self.le_len.get(&v).cloned() else {
            return;
        };
        let id = self.var_id(v);
        if let Ok(idx) = self.flow.le_stated.binary_search(&id) {
            self.flow.le_stated.remove(idx);
        }
        let vb = self.var_base(v);
        for &(p, c) in &bounds {
            if self.rebound.contains(&p) && !self.query(vb, self.len_base(p), c) {
                return;
            }
        }
        if let Err(idx) = self.flow.le_stated.binary_search(&id) {
            self.flow.le_stated.insert(idx, id);
        }
    }

    pub fn compound_sum(&mut self, a: NodeId) -> NodeId {
        if let Some(&bin) = self.compound_sums.get(&a) {
            return bin;
        }
        let n = &self.ast.nodes[a];
        let (op, lhs, rhs) = match n.kind {
            NodeKind::Assign { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        let bop = if op == TType::PlusEq {
            TType::Plus
        } else {
            TType::Minus
        };
        let mut bin = Node::new(NodeKind::Binary { op: bop, lhs, rhs }, n.line);
        bin.expr_type = self.ast.nodes[lhs].expr_type;
        let bin_id = self.ast.nodes.len();
        self.ast.nodes.push(bin);
        self.compound_sums.insert(a, bin_id);
        bin_id
    }

    pub fn var_kill_write(&mut self, v: VarDefId) {
        if Self::int_base_var(self.ast, Some(v)) {
            let target = self.owner_target(Some(v));
            self.note_int(target);
        }
        if self.mode == Mode::Record {
            self.record_set(v, Term::default(), false);
        }
        self.bump_var(v, false);
    }

    pub fn var_storage(&self, v: VarDefId) -> IntStorage {
        self.ast.vardefs[v]
            .ty
            .and_then(|id| match self.ast.types[id].kind {
                TypeKind::PrimInt(s) => Some(s),
                _ => None,
            })
            .unwrap_or(IntStorage::I64)
    }

    pub fn in_unit(&self, n: NodeId) -> bool {
        match &self.ast.nodes[n].kind {
            NodeKind::IntLit {
                val, is_uns: false, ..
            } => *val == 0 || *val == 1,
            NodeKind::Block { stmts, tail, .. } => {
                stmts.is_empty() && tail.is_some_and(|t| self.in_unit(t))
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                else_b.is_some_and(|eb| self.in_unit(*then_b) && self.in_unit(eb))
            }
            _ => false,
        }
    }

    pub fn writes_var(&self, n: NodeId, v: VarDefId) -> bool {
        let is_w = match &self.ast.nodes[n].kind {
            NodeKind::Assign { lhs, .. } | NodeKind::IncDec { lhs, .. } => {
                self.ast.nodes[*lhs].vdef == Some(v)
            }
            NodeKind::VarDecl { .. } => self.ast.nodes[n].defs.contains(&v),
            _ => false,
        };
        if is_w {
            return true;
        }
        let mut found = false;
        crate::clone::walk::children(self.ast, n, |ch| {
            if !found && self.writes_var(ch, v) {
                found = true;
            }
        });
        found
    }

    pub fn is_unit_step(&self, a: NodeId, v: VarDefId) -> bool {
        match &self.ast.nodes[a].kind {
            NodeKind::Assign {
                op: TType::PlusEq,
                rhs,
                ..
            } => !self.ast.nodes[a].pointee && self.in_unit(*rhs) && !self.writes_var(*rhs, v),
            _ => false,
        }
    }

    pub fn steps_of(&self, n: NodeId, v: VarDefId) -> i64 {
        match &self.ast.nodes[n].kind {
            NodeKind::Assign { lhs, .. } => {
                if self.ast.nodes[*lhs].vdef == Some(v) {
                    return if self.is_unit_step(n, v) {
                        1
                    } else {
                        Self::INF
                    };
                }
            }
            NodeKind::IncDec { op, lhs, .. } => {
                if self.ast.nodes[*lhs].vdef == Some(v) {
                    return if *op == TType::Inc { 1 } else { Self::INF };
                }
            }
            NodeKind::VarDecl { .. } if self.ast.nodes[n].defs.contains(&v) => return Self::INF,
            NodeKind::While { .. }
            | NodeKind::LoopExpr { .. }
            | NodeKind::ForLoop { .. }
            | NodeKind::FunVal { .. } => {
                return if self.writes_var(n, v) { Self::INF } else { 0 };
            }
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                let arms = self
                    .steps_of(*then_b, v)
                    .max(else_b.map_or(0, |eb| self.steps_of(eb, v)));
                return Self::sat_add(self.steps_of(*cond, v), arms);
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let m = arms
                    .iter()
                    .filter_map(|a| a.body)
                    .map(|b| self.steps_of(b, v))
                    .max()
                    .unwrap_or(0);
                return Self::sat_add(self.steps_of(*scrutinee, v), m);
            }
            _ => {}
        }
        let mut s = 0i64;
        crate::clone::walk::children(self.ast, n, |ch| s = Self::sat_add(s, self.steps_of(ch, v)));
        s
    }

    pub fn step_write(&mut self, v: VarDefId) -> bool {
        let target = self.owner_target(Some(v));
        self.note_int(target);
        if self.mode == Mode::Record {
            self.record_shift(v, 1);
        }
        if self.mode == Mode::Kills {
            self.bump_var(v, true);
            return false;
        }
        let (_, hi) = int_range(self.var_storage(v));
        let old = self.var_base(v);
        let nowrap = self.query(old, Self::zero(), Self::sat_sub(hi, 1));
        self.bump_var(v, false);
        if nowrap {
            let nw = self.var_base(v);
            self.add_fact_b(old, nw, 0);
            self.add_fact_b(nw, old, 1);
        }
        nowrap
    }

    pub fn step_counters(&self, body: NodeId) -> Vec<VarDefId> {
        let (mut written, mut stack) = (Vec::new(), vec![body]);
        while let Some(n) = stack.pop() {
            if let NodeKind::Assign { lhs, .. } | NodeKind::IncDec { lhs, .. } =
                self.ast.nodes[n].kind
                && let Some(v) = self.ast.nodes[lhs].vdef
                && !written.contains(&v)
            {
                written.push(v);
            }
            crate::clone::walk::children(self.ast, n, |ch| stack.push(ch));
        }
        written.retain(|&v| {
            let vd = &self.ast.vardefs[v];
            Self::int_base_var(self.ast, Some(v))
                && !vd.captured
                && !vd.is_global
                && !self.addrof.contains(&v)
                && self.steps_of(body, v) <= 1
        });
        written
    }

    pub fn chain_of(&self, n: NodeId) -> Chain {
        let (mut ch, mut midcross, mut cur) = (Chain::default(), false, n);
        loop {
            if matches!(self.ast.nodes[cur].kind, NodeKind::Ident { .. }) {
                let Some(root) = self.ast.nodes[cur].vdef else {
                    return ch;
                };
                let rref = self.ast.vardefs[root]
                    .ty
                    .is_some_and(|t| self.ast.types[t].is_ref_or_slice());
                ch.root = Some(root);
                ch.any_cross = midcross || rref;
                ch.root_only_cross = rref && !midcross;
                ch.kind = ChainKind::Ok;
                return ch;
            }
            if let NodeKind::Dot { obj, .. } = self.ast.nodes[cur].kind
                && self.ast.nodes[cur].field_idx >= 0
            {
                if cur != n && Self::reads_stored_ref(self.ast, cur) {
                    midcross = true;
                }
                cur = obj;
                continue;
            }
            if matches!(self.ast.nodes[cur].kind, NodeKind::Index { .. }) {
                ch.kind = ChainKind::Index;
            }
            return ch;
        }
    }

    pub fn pointee_write_kill(&mut self, lval: NodeId, pt: Option<TypeId>) {
        let slice = is_slice(self.ast, pt);
        let (mut tk, mut tu) = (UltKind::Opaque, None);
        if let Some(v) = self.ast.nodes[lval].vdef {
            let (k, u) = self.ult_of_w(Some(v), slice);
            tk = k;
            tu = u;
        }
        if slice {
            self.slot_write_kill(tk, tu);
            return;
        }
        if Self::holds_len(self.ast, pt, true, true, 0) {
            self.storage_write_kill(tk, tu, None, None);
        }
        if is_prim_int(self.ast, pt) {
            if tk == UltKind::Owned {
                if let Some(tu_id) = tu
                    && is_prim_int(self.ast, self.ast.vardefs[tu_id].ty)
                {
                    let target = self.owner_target(Some(tu_id));
                    self.note_int(target);
                    if self.mode == Mode::Record {
                        self.record_set(tu_id, Term::default(), false);
                    }
                    self.bump_var(tu_id, false);
                }
            } else {
                let target = self.ult_target(tk, tu);
                self.note_int(target);
                for v in self.int_vars.iter().copied().collect::<Vec<_>>() {
                    if self.reach(Some(v)) {
                        self.bump_var(v, false);
                    }
                }
            }
        }
    }
}
