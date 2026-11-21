use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::diag::{CompileError, Diagnostic, Line};
use crate::token::TType;

use super::state::*;

impl<'a> Bce<'a> {
    pub fn record_line(&mut self, l: Line, elided: bool) {
        let entry = self.line_out.entry((l.file_idx, l.line)).or_insert((0, 0));
        if elided {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
    }

    pub fn judge_index(&mut self, ix: NodeId, lent: Term) {
        if self.mode == Mode::Kills {
            return;
        }
        let (obj, idx) = match self.ast.nodes[ix].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return,
        };
        let it = self.term_of(Some(idx));
        let proven = lent.ok
            && it.ok
            && self.query(Self::zero(), it.b, it.off)
            && self.query(
                it.b,
                lent.b,
                Self::sat_sub(Self::sat_sub(lent.off, it.off), 1),
            )
            || self.index_by_pool_type(ix)
            || self.index_by_index_of(ix);

        if self.probing {
            if !proven && !super::index_in_range_by_type(self.ast, ix) {
                self.probe_fail = true;
            }
            return;
        }

        if self.mode == Mode::Judge {
            self.idx_total += 1;
            let ok = proven;
            if ok {
                self.ast.nodes[ix].nobc = true;
                self.idx_elided += 1;
            }
            let line = self.ast.nodes[ix].line;
            self.record_line(line, ok);
            if !ok && self.in_checkfree_span(line) {
                let why = self.why_index_kept(idx, Some(obj), it, lent, -1, None);
                let shown = self.index_text(ix, obj, idx);
                let why = match self.expr_text(idx) {
                    folded if folded != shown => {
                        why.replace(&format!("{folded} "), &format!("{shown} "))
                    }
                    _ => why,
                };
                let what = self.expr_text(ix);
                self.kept_in_checkfree_at(line, &why, Some(&what));
            }
        }
        self.checked_facts(it, lent, -1);
    }

    /// Whether index node ix needs no check by its index's type (§3.11: an
    /// `I in a` is below a.len, and indexing a with it needs no check): the
    /// index is of an index (not bound) type of pool a, and the indexed
    /// array is a's storage itself, named or reached through a reference
    /// rooted exactly at it, of a's grow-only array type (no element or
    /// field of it has that type). §10.5: values of `I in a` are statically
    /// bounded by `a.len` because `a` never shrinks.
    pub fn index_by_pool_type(&mut self, ix: NodeId) -> bool {
        let (obj, idx) = match self.ast.nodes[ix].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return false,
        };
        let Some(it) = self.ast.nodes[idx].expr_type else {
            return false;
        };
        let te = &self.ast.types[it];
        if !te.is_index_t() {
            return false;
        }
        let Some(ti) = te.ix.as_ref() else {
            return false;
        };
        if ti.upto {
            return false;
        }
        let Some(arr) = ti.arr else { return false };
        let Some(pid) = self.ix_pid.get(&arr).copied().filter(|&p| p >= 0) else {
            return false;
        };
        let mut at = self.ast.nodes[obj].expr_type;
        if let Some(a) = at
            && self.ast.types[a].is_plain_ref()
        {
            at = self.ast.types[a].ref_sub();
        }
        let Some(at) = at else { return false };
        if !matches!(
            self.ast.types[at].kind,
            TypeKind::Array {
                akind: ArrayKind::Grow,
                ..
            }
        ) {
            return false;
        }
        if self.place_of(obj, None, None, None) == pid {
            return true;
        }
        if !matches!(self.ast.nodes[obj].kind, NodeKind::Ident { .. }) {
            return false;
        }
        let Some(ov) = self.ast.nodes[obj].vdef else {
            return false;
        };
        let roots = &self.ast.vardefs[ov].ref_prov.roots;
        if !roots.exact() {
            return false;
        }
        let r = roots.root(&self.ast.vardefs);
        r.is_some() && self.place_of_var(r) == pid
    }

    /// Whether index node ix's index is `a.index_of(r)` of the array a it
    /// indexes (§3.3: `(addr - base) / elemsize` of an r rooted at a
    /// exactly, so an element's index, below a.len; nothing runs between it
    /// and the indexing that could shrink a).
    pub fn index_by_index_of(&mut self, ix: NodeId) -> bool {
        let (obj, idx) = match self.ast.nodes[ix].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return false,
        };
        if !matches!(self.ast.nodes[idx].kind, NodeKind::Call { .. }) {
            return false;
        }
        if self.ast.nodes[idx]
            .call_info
            .as_ref()
            .is_none_or(|ci| ci.builtin != BuiltinKind::IndexOf as i32)
        {
            return false;
        }
        let an = self.ast.arg_nodes(idx);
        let Some(&recv) = an.first() else {
            return false;
        };
        let p = self.place_of(obj, None, None, None);
        p >= 0 && p == self.place_of(recv, None, None, None)
    }

    pub fn judge_index_cast(&mut self, ac: NodeId) {
        if self.mode == Mode::Kills {
            return;
        }
        let (expr, to_type) = match self.ast.nodes[ac].kind {
            NodeKind::AsCast { expr, ty, .. } => (expr, ty),
            _ => return,
        };
        let t = &self.ast.types[to_type];
        let pit =
            t.ix.as_ref()
                .and_then(|i| i.arr)
                .and_then(|arr| self.ix_pid.get(&arr).copied());
        let lent = if let Some(pid) = pit {
            if pid >= 0 {
                Term {
                    ok: true,
                    b: self.len_base(pid),
                    off: 0,
                }
            } else {
                Term::default()
            }
        } else {
            Term::default()
        };
        let slack = if t.ix.as_ref().is_some_and(|i| i.upto) {
            0
        } else {
            -1
        };
        let xt = self.term_of(Some(expr));
        let proven = lent.ok
            && xt.ok
            && self.query(Self::zero(), xt.b, xt.off)
            && self.query(
                xt.b,
                lent.b,
                Self::sat_add(Self::sat_sub(lent.off, xt.off), slack),
            );

        if self.probing {
            if !proven {
                self.probe_fail = true;
            }
            return;
        }

        if self.mode == Mode::Judge {
            self.idx_total += 1;
            let ok = proven;
            if ok {
                self.ast.nodes[ac].nobc = true;
                self.idx_elided += 1;
            }
            let line = self.ast.nodes[ac].line;
            self.record_line(line, ok);
            if !ok && self.in_checkfree_span(line) {
                let why = self.why_index_kept(expr, None, xt, lent, slack, Some(to_type));
                self.kept_in_checkfree(line, &why);
            }
        }
        self.checked_facts(xt, lent, slack);
    }

    pub fn checked_facts(&mut self, x: Term, lent: Term, slack: i64) {
        if !x.ok {
            return;
        }
        let z = Self::zero();
        self.add_fact_b(z, x.b, x.off);
        if lent.ok {
            self.add_fact_b(
                x.b,
                lent.b,
                Self::sat_add(Self::sat_sub(lent.off, x.off), slack),
            );
        }
        self.quot_back_term(&x);
    }

    pub fn slice_bound(
        &mut self,
        bn: Option<NodeId>,
        from_end: bool,
        lent: Term,
        dflt: Term,
    ) -> Term {
        let Some(bn_id) = bn else {
            return dflt;
        };
        let t = self.term_of(Some(bn_id));
        if !t.ok {
            return Term::default();
        }
        if !from_end {
            return t;
        }
        if t.b.kind != BaseKind::Zero || !lent.ok {
            return Term::default();
        }
        Term {
            ok: true,
            b: lent.b,
            off: Self::sat_sub(lent.off, t.off),
        }
    }

    pub fn judge_slice(&mut self, se: NodeId, lent: Term, lot: Term, hit: Term) {
        if self.probing {
            self.probe_fail = true;
            return;
        }
        self.sl_total += 1;
        let z = Self::zero();
        let ok = lent.ok
            && lot.ok
            && hit.ok
            && self.query(z, lot.b, lot.off)
            && self.query(lot.b, hit.b, Self::sat_sub(hit.off, lot.off))
            && self.query(hit.b, lent.b, Self::sat_sub(lent.off, hit.off));

        if ok {
            self.ast.nodes[se].nobc = true;
            self.sl_elided += 1;
        }
        let line = self.ast.nodes[se].line;
        self.record_line(line, ok);
        if !ok && self.in_checkfree_span(line) {
            let obj = match self.ast.nodes[se].kind {
                NodeKind::SliceExpr { obj, .. } => obj,
                _ => return,
            };
            let why = self.why_slice_kept(se, obj, lent, lot, hit);
            self.kept_in_checkfree(line, &format!("slice {}: {}", self.expr_text(se), why));
        }
    }

    pub fn in_checkfree_span(&self, l: Line) -> bool {
        self.checkfree_spans.iter().any(|sp| sp.contains(l))
    }

    pub fn expr_text(&self, n: NodeId) -> String {
        let mut s = String::new();
        crate::dump::expr::dump_node(self.ast, n, &mut s, 0, true);
        s
    }

    pub fn type_name(&self, t: TypeId) -> String {
        let mut s = String::new();
        crate::dump::dump_type(self.ast, t, &mut s, usize::MAX);
        s
    }

    pub fn kept_in_checkfree(&mut self, l: Line, why: &str) {
        self.kept_in_checkfree_at(l, why, None);
    }

    /// `kept_in_checkfree`, knowing the expression whose check is kept: a
    /// handler's body for a checkfree member names it (effects §3.1).
    pub fn kept_in_checkfree_at(&mut self, l: Line, why: &str, what: Option<&str>) {
        let mut chosen: Option<&Span> = None;
        for sp in &self.checkfree_spans {
            if sp.contains(l) {
                match chosen {
                    Some(cur) => {
                        if sp.size() < cur.size() {
                            chosen = Some(sp);
                        }
                    }
                    None => {
                        chosen = Some(sp);
                    }
                }
            }
        }
        let Some(sp) = chosen else {
            return;
        };
        let sf = &self.ast.functions[sp.sf];
        let qname = &sf.qname;
        let property = if sf.verified_props.iter().any(|p| p == "total") {
            "total"
        } else {
            "abortfree"
        };
        let msg = match (self.ast.surface.checkfree_bodies.get(qname), what) {
            _ if sp.block => {
                format!("a block verified({property}) fn {qname} calls keeps a bounds check: {why}")
            }
            (Some(body), Some(what)) => format!("{body} keeps a bounds check: {what}: {why}"),
            (Some(body), None) => format!("{body} keeps a bounds check: {why}"),
            (None, _) => format!("verified({property}) fn {qname} keeps a bounds check: {why}"),
        };
        for f in &self.checkfree_fails {
            if f.line.file_idx == l.file_idx && f.line.line == l.line && f.why == msg {
                return;
            }
        }
        self.checkfree_fails.push(KeptCheck { line: l, why: msg });
    }

    pub fn why_index_kept(
        &self,
        x: NodeId,
        obj: Option<NodeId>,
        xt: Term,
        lent: Term,
        slack: i64,
        into: Option<TypeId>,
    ) -> String {
        let xs = self.expr_text(x);
        let arr_name = into
            .and_then(|tid| self.ast.types[tid].ix.as_ref())
            .and_then(|i| i.arr)
            .map(|v| self.ast.vardefs[v].name.clone())
            .unwrap_or_default();
        let against = if let Some(o) = obj {
            format!("{}.len", self.expr_text(o))
        } else {
            format!("{arr_name}.len")
        };
        if !lent.ok {
            let what = if let Some(o) = obj {
                self.expr_text(o)
            } else {
                arr_name
            };
            return format!("the length of {what} is not one the analysis tracks here");
        }
        let t = self.ast.nodes[x].expr_type;
        let is_idx = t.is_some_and(|tid| self.ast.types[tid].is_index_t());
        if matches!(
            self.ast.nodes[x].kind,
            NodeKind::Index { .. } | NodeKind::Dot { .. } | NodeKind::Call { .. }
        ) && !is_idx
        {
            return format!(
                "{xs} is read out of an element, a field or a call result, whose value the \
                 analysis does not know; an index type (`u32 in a`) for what is stored there \
                 carries it (§3.11)"
            );
        }
        if !xt.ok {
            if matches!(self.ast.nodes[x].kind, NodeKind::Ident { .. })
                && t.is_some_and(|tid| {
                    matches!(self.ast.types[tid].kind, TypeKind::PrimInt(IntStorage::U64))
                })
            {
                return format!(
                    "{xs} is a u64 variable, which the analysis does not track; an i64 or an \
                     index type is"
                );
            }
            // Nothing the analysis tracks bounds it (proofs §4.2: a fact
            // holds while the places it reads are unchanged).
            let rel = if slack < 0 { " < " } else { " <= " };
            return format!("nothing shows {xs}{rel}{against}");
        }
        if !self.query(Self::zero(), xt.b, xt.off) {
            return format!("nothing shows {xs} >= 0");
        }
        let rel = if slack < 0 { " < " } else { " <= " };
        if is_idx && let Some(obj_id) = obj {
            let tid = t.unwrap();
            let t_arr_name = self.ast.types[tid]
                .ix
                .as_ref()
                .and_then(|i| i.arr)
                .map(|v| self.ast.vardefs[v].name.clone())
                .unwrap_or_default();
            // An instance's pool is reached by calling its member.
            let t_arr_name = self
                .ast
                .surface
                .display
                .iter()
                .find(|(from, _)| *from == t_arr_name)
                .and_then(|(_, to)| to.split_once('.'))
                .map(|(g, m)| format!("{g}::{m}()"))
                .unwrap_or(t_arr_name);
            return format!(
                "nothing shows {xs}{rel}{against}; {xs} is a {}, so showing `{}.len >= \
                 {t_arr_name}.len` where neither changes after it would settle it",
                self.type_name(tid),
                self.expr_text(obj_id)
            );
        }
        format!("nothing shows {xs}{rel}{against}")
    }

    pub fn why_slice_kept(
        &self,
        _se: NodeId,
        obj: NodeId,
        lent: Term,
        lot: Term,
        hit: Term,
    ) -> String {
        let obj_text = self.expr_text(obj);
        if !lent.ok {
            format!("the length of {obj_text} is not one the analysis tracks here")
        } else if !lot.ok || !hit.ok {
            "the analysis cannot relate the slice's bounds to the length".to_string()
        } else if !self.query(Self::zero(), lot.b, lot.off) {
            "nothing shows the lower bound >= 0".to_string()
        } else if !self.query(lot.b, hit.b, Self::sat_sub(hit.off, lot.off)) {
            "nothing shows the lower bound <= the upper bound".to_string()
        } else {
            format!("nothing shows the upper bound <= {obj_text}.len")
        }
    }

    pub fn checkfree_error(&self) -> CompileError {
        let mut diags = Vec::new();
        let mut msg = String::new();
        for f in &self.checkfree_fails {
            let why = crate::ast::surface::display_names(&f.why, &self.ast.surface.display);
            let mut d = Diagnostic::new(f.line.file_idx, f.line.line, f.line.col, why);
            d.text = self.ast.diagnostic_text(&d, true);
            if !msg.is_empty() {
                msg.push('\n');
            }
            msg.push_str(&d.text);
            diags.push(d);
        }
        CompileError {
            message: msg,
            diags,
        }
    }

    pub fn add_cond(&mut self, c: NodeId, truth: bool) {
        if self.mode == Mode::Kills {
            return;
        }
        if let NodeKind::Unary {
            op: TType::Not,
            expr,
        } = self.ast.nodes[c].kind
        {
            self.add_cond(expr, !truth);
            return;
        }
        let (mut op, lhs, rhs) = match self.ast.nodes[c].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => return,
        };
        if (op == TType::AndAnd && truth) || (op == TType::OrOr && !truth) {
            self.add_cond(lhs, truth);
            self.add_cond(rhs, truth);
            return;
        }
        if !matches!(
            op,
            TType::Lt | TType::Gt | TType::LtEq | TType::GtEq | TType::Eq | TType::Neq
        ) {
            return;
        }
        let lt_ty = self.ast.nodes[lhs].expr_type;
        let rt_ty = self.ast.nodes[rhs].expr_type;
        if !Self::machine_int(self.ast, lt_ty) || !Self::machine_int(self.ast, rt_ty) {
            return;
        }
        let lt = self.term_of(Some(lhs));
        let rt = self.term_of(Some(rhs));
        if !lt.ok || !rt.ok || !self.cmp_admissible(&lt) || !self.cmp_admissible(&rt) {
            return;
        }
        if !truth {
            op = match op {
                TType::Lt => TType::GtEq,
                TType::LtEq => TType::Gt,
                TType::Gt => TType::LtEq,
                TType::GtEq => TType::Lt,
                TType::Eq => TType::Neq,
                _ => TType::Eq,
            };
        }
        self.add_cmp(lt, rt, op);
    }

    pub fn cond_facts(&mut self, c: NodeId, truth: bool) {
        self.add_cond(c, truth);
    }

    pub fn add_cmp(&mut self, lt: Term, rt: Term, op: TType) {
        fn le(bce: &mut Bce, x: Term, y: Term, d: i64) {
            bce.add_fact_b(x.b, y.b, Bce::sat_add(Bce::sat_sub(y.off, x.off), d));
        }
        match op {
            TType::Lt => le(self, lt, rt, -1),
            TType::LtEq => le(self, lt, rt, 0),
            TType::Gt => le(self, rt, lt, -1),
            TType::GtEq => le(self, rt, lt, 0),
            TType::Eq => {
                le(self, lt, rt, 0);
                le(self, rt, lt, 0);
            }
            _ => {
                if self.query(rt.b, lt.b, Self::sat_sub(lt.off, rt.off)) {
                    le(self, rt, lt, -1);
                } else if self.query(lt.b, rt.b, Self::sat_sub(rt.off, lt.off)) {
                    le(self, lt, rt, -1);
                }
            }
        }
    }

    pub fn probe_shape(&self, n: NodeId, index: &mut bool) -> bool {
        let node = &self.ast.nodes[n];
        if matches!(node.kind, NodeKind::Index { .. }) {
            *index = true;
        } else if !matches!(
            node.kind,
            NodeKind::Binary { .. }
                | NodeKind::Unary { .. }
                | NodeKind::Ident { .. }
                | NodeKind::Dot { .. }
                | NodeKind::AsCast { .. }
                | NodeKind::IntLit { .. }
                | NodeKind::FltLit { .. }
                | NodeKind::BoolLit(_)
                | NodeKind::NullLit
        ) {
            return false;
        }
        let mut ok = true;
        crate::clone::walk::children(self.ast, n, |ch| {
            ok = ok && self.probe_shape(ch, index);
        });
        ok
    }

    pub fn probe_right(&mut self, bn: NodeId) {
        let rhs = match self.ast.nodes[bn].kind {
            NodeKind::Binary { rhs, .. } => rhs,
            _ => return,
        };
        let mut index = false;
        if !self.probe_shape(rhs, &mut index) || !index {
            return;
        }
        let saved_flow = self.flow.clone();
        let saved_derived = self.derived.clone();
        self.probing = true;
        self.probe_fail = false;
        self.walk(rhs);
        self.probing = false;
        self.flow = saved_flow;
        self.derived = saved_derived;
        let fail = self.probe_fail;
        let cur_spec = self.ast.nodes[bn].spec_idx;
        self.ast.nodes[bn].spec_idx = if fail || cur_spec < 0 { -1 } else { 1 };
    }

    pub fn note_var(&mut self, v: VarDefId) {
        if Self::int_base_var(self.ast, Some(v)) {
            self.int_vars.insert(v);
        }
    }

    pub fn note_addr(&mut self, n: NodeId) {
        let mut cur = n;
        loop {
            if matches!(self.ast.nodes[cur].kind, NodeKind::Ident { .. }) {
                if let Some(v) = self.ast.nodes[cur].vdef {
                    self.addrof.insert(v);
                    let (k, u) = self.ult_of(Some(v), false);
                    if k == UltKind::Owned
                        && let Some(uid) = u
                        && uid != v
                    {
                        self.addrof.insert(uid);
                    }
                }
                return;
            }
            if let NodeKind::Dot { obj, .. } = self.ast.nodes[cur].kind {
                cur = obj;
                continue;
            }
            if let NodeKind::Index { obj, .. } = self.ast.nodes[cur].kind {
                cur = obj;
                continue;
            }
            if let NodeKind::Unary { expr, .. } = self.ast.nodes[cur].kind {
                cur = expr;
                continue;
            }
            return;
        }
    }

    pub fn mark_addr(&mut self, n: NodeId) {
        self.note_addr(n);
    }

    pub fn note_place(&mut self, n: NodeId) {
        self.place_of(n, None, None, None);
    }

    pub fn pivot_var(&self, n: NodeId) -> Option<VarDefId> {
        let node = &self.ast.nodes[n];
        if matches!(node.kind, NodeKind::Ident { .. }) {
            return node.vdef;
        }
        if let NodeKind::Binary { op, lhs, rhs } = node.kind
            && (op == TType::Plus || op == TType::Minus)
        {
            if let Some(v) = self.pivot_var(lhs) {
                return Some(v);
            }
            return self.pivot_var(rhs);
        }
        None
    }

    pub fn note_rel(&mut self, obj: NodeId, idx: Option<NodeId>) {
        let Some(v) = idx.and_then(|i| self.pivot_var(i)) else {
            return;
        };
        let pid = self.place_of(obj, None, None, None);
        if pid >= 0 {
            self.rel_pids.entry(v).or_default().insert(pid);
        }
    }

    pub fn judge_unary(&mut self, n: NodeId, op: TType, expr: NodeId, start_gen: i32) {
        if op == TType::Minus
            && self.mode == Mode::Judge
            && self.next_gen == start_gen
            && let Some(tid) = self.ast.nodes[expr].expr_type
            && let TypeKind::PrimInt(s) = self.ast.types[tid].kind
            && s != IntStorage::Varint
        {
            let xt = self.term_of(Some(expr));
            let lo_min = crate::ast::types::int_range(s)
                .0
                .saturating_add(1)
                .max(1 - Self::CCAP);
            if crate::ast::types::is_unsigned(s)
                || (self.cmp_admissible(&xt)
                    && self.query(Self::zero(), xt.b, Self::sat_sub(xt.off, lo_min)))
            {
                self.ast.nodes[n].nobc = true;
            }
        }
    }

    pub fn judge_int_cast(&mut self, n: NodeId, start_gen: i32) {
        if self.mode == Mode::Judge && self.next_gen == start_gen {
            let ct = self.cast_term(n);
            if ct.ok && self.cmp_admissible(&ct) {
                self.ast.nodes[n].nobc = true;
            }
        }
    }

    pub fn judge_push(&mut self, n: NodeId, rn: Option<NodeId>, recv_pid: i32, recv_moved: bool) {
        if self.mode == Mode::Judge && !recv_moved && recv_pid >= 0 {
            let cap = self.places[recv_pid as usize].cap;
            if cap >= 0 && self.query(self.len_base(recv_pid), Self::zero(), cap - 1) {
                self.ast.nodes[n].nobc = true;
            }
        }
        if !self.ast.nodes[n].nobc && self.limited_recv(rn, recv_pid) {
            self.kept_array_op(n, rn, "push", "may exceed {x}'s capacity");
        }
    }

    pub fn judge_append(
        &mut self,
        n: NodeId,
        rn: Option<NodeId>,
        recv_pid: i32,
        recv_moved: bool,
        st: Term,
    ) {
        if self.mode == Mode::Judge
            && !recv_moved
            && recv_pid >= 0
            && st.ok
            && self.cmp_admissible(&st)
        {
            let cap = self.places[recv_pid as usize].cap;
            let sb = self.bounds_of(&st);
            if cap >= 0
                && sb.ok
                && sb.lo >= 0
                && self.query(self.len_base(recv_pid), Self::zero(), cap - sb.hi)
            {
                self.ast.nodes[n].nobc = true;
            }
        }
        if !self.ast.nodes[n].nobc && self.limited_recv(rn, recv_pid) {
            self.kept_array_op(n, rn, "append", "may exceed {x}'s capacity");
        }
    }

    pub fn judge_popn(&mut self, n: NodeId, rn: Option<NodeId>, lt: Term, nt: Term) {
        if self.mode == Mode::Judge
            && lt.ok
            && nt.ok
            && self.cmp_admissible(&nt)
            && self.query(Self::zero(), nt.b, nt.off)
            && self.query(nt.b, lt.b, Self::sat_sub(lt.off, nt.off))
        {
            self.ast.nodes[n].nobc = true;
        }
        if !self.ast.nodes[n].nobc {
            self.kept_array_op(n, rn, "pop_n", "may remove more than {x} holds");
        }
    }

    pub fn assume_head_invariants(&mut self, body: NodeId) {
        let NodeKind::Block { stmts, .. } = &self.ast.nodes[body].kind else {
            return;
        };
        for s in stmts.clone() {
            if !self.ast.nodes[s].implicit {
                break;
            }
            let NodeKind::Call { args, .. } = &self.ast.nodes[s].kind else {
                break;
            };
            if self.ast.nodes[s]
                .call_info
                .as_ref()
                .is_none_or(|ci| ci.builtin != BuiltinKind::Assume as i32)
                || args.len() != 1
            {
                break;
            }
            let cond = args[0];
            if !self.has_kill_effects(cond) {
                self.cond_facts(cond, true);
            }
        }
    }
}
