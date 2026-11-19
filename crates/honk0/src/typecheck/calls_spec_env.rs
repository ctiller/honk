use std::collections::HashSet;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn narrowed_optionals(&self, mi: &MatchInfo) -> Vec<VarDefId> {
        let mut out = Vec::new();
        let mut seenvars = HashSet::new();
        let mut seenenvs = HashSet::new();

        let optional = |tc: &Self, v: VarDefId| -> bool {
            let vd = &tc.ast.vardefs[v];
            if vd.narrowed.is_none() {
                return false;
            }
            let Some(ty) = vd.ty else {
                return false;
            };
            matches!(tc.ast.types[ty].kind, TypeKind::Ref { optional: true, .. })
        };

        for &v in &self.narrowedglobals {
            if optional(self, v) && seenvars.insert(v) {
                out.push(v);
            }
        }

        fn addenv(
            tc: &TypeCheck<'_>,
            e: Option<FnSpecId>,
            mut fi: isize,
            out: &mut Vec<VarDefId>,
            seenvars: &mut HashSet<VarDefId>,
            seenenvs: &mut HashSet<Option<FnSpecId>>,
        ) {
            if e.is_some() && !seenenvs.insert(e) {
                return;
            }
            while fi >= 0 {
                let fi_u = fi as usize;
                let end = if fi_u + 1 < tc.frames.len() {
                    tc.frames[fi_u + 1].varbase
                } else {
                    tc.vars.len()
                };
                for i in tc.frames[fi_u].varbase..end {
                    let v = tc.vars[i];
                    let vd = &tc.ast.vardefs[v];
                    if vd.narrowed.is_some()
                        && let Some(ty) = vd.ty
                        && matches!(tc.ast.types[ty].kind, TypeKind::Ref { optional: true, .. })
                        && seenvars.insert(v)
                    {
                        out.push(v);
                    }
                }
                fi = tc.frames[fi_u].lexframe;
            }
            let mut sp = e;
            while let Some(s) = sp {
                for (_, fb) in &tc.ast.fnspecs[s].fn_vals {
                    addenv(tc, fb.env, tc.lex_frame_fb(fb), out, seenvars, seenenvs);
                }
                sp = tc.ast.fnspecs[s].lex_parent;
            }
        }

        let fi = self.lex_frame_sf(mi.env, mi.sf.unwrap());
        addenv(self, mi.env, fi, &mut out, &mut seenvars, &mut seenenvs);
        for (_, fb) in &mi.fnvals {
            addenv(
                self,
                fb.env,
                self.lex_frame_fb(fb),
                &mut out,
                &mut seenvars,
                &mut seenenvs,
            );
        }
        out
    }

    pub fn env_read_of(&self, vd: VarDefId) -> EnvRead {
        let v = &self.ast.vardefs[vd];
        EnvRead {
            var: vd,
            assigned: v.assigned,
            maybe_assigned: v.maybe_assigned,
            ref_root_known: v.ref_root_known,
            ref_prov: v.ref_prov.clone(),
            contents: v.contents.clone(),
            content_byte_view: v.content_byte_view,
            slot_ref: v.slot_ref,
        }
    }

    pub fn note_env_read(&mut self, vd: VarDefId) {
        let spec = self.cur_real_frame().spec;
        let Some(spec) = spec else {
            return;
        };
        if self.ast.vardefs[vd].is_global || self.ast.vardefs[vd].owner_spec == Some(spec) {
            return;
        }
        if self.ast.fnspecs[spec].env_reads.iter().any(|r| r.var == vd) {
            return;
        }
        let er = self.env_read_of(vd);
        self.ast.fnspecs[spec].env_reads.push(er);
    }

    pub fn note_callee_env_reads(&mut self, callee: FnSpecId) {
        let spec = self.cur_real_frame().spec;
        let Some(spec) = spec else {
            return;
        };
        if spec == callee {
            return;
        }
        let callee_reads = self.ast.fnspecs[callee].env_reads.clone();
        for r in callee_reads {
            if self.ast.vardefs[r.var].owner_spec == Some(spec) {
                continue;
            }
            let known = self.ast.fnspecs[spec]
                .env_reads
                .iter()
                .any(|s| s.var == r.var);
            if !known {
                self.ast.fnspecs[spec].env_reads.push(r);
            }
        }
    }

    pub fn env_is(&self, vd: VarDefId, r: &EnvRead) -> bool {
        let v = &self.ast.vardefs[vd];
        v.assigned == r.assigned
            && (v.is_var || v.maybe_assigned == r.maybe_assigned)
            && v.ref_root_known == r.ref_root_known
            && v.ref_prov == r.ref_prov
            && v.contents == r.contents
            && v.content_byte_view == r.content_byte_view
            && v.slot_ref == r.slot_ref
    }

    pub fn env_unchanged(&self, spec: FnSpecId) -> bool {
        for r in &self.ast.fnspecs[spec].env_reads {
            if !self.env_is(r.var, r) {
                return false;
            }
        }
        true
    }

    pub fn record_env_exits(&mut self, spec: FnSpecId) {
        self.ast.fnspecs[spec].env_exits.clear();
        let vars: Vec<VarDefId> = self.ast.fnspecs[spec]
            .env_reads
            .iter()
            .map(|r| r.var)
            .collect();
        for v in vars {
            let er = self.env_read_of(v);
            self.ast.fnspecs[spec].env_exits.push(er);
        }
    }

    pub fn replay_env_exits(&mut self, spec: FnSpecId) {
        let exits = self.ast.fnspecs[spec].env_exits.clone();
        for x in exits {
            let v = x.var;
            self.ast.vardefs[v].assigned = x.assigned;
            self.ast.vardefs[v].maybe_assigned =
                self.ast.vardefs[v].maybe_assigned || x.maybe_assigned;
            if self.env_is(v, &x) {
                continue;
            }
            self.ast.vardefs[v].ref_root_known = x.ref_root_known;
            self.ast.vardefs[v].ref_prov = x.ref_prov;
            self.ast.vardefs[v].contents = x.contents;
            self.ast.vardefs[v].content_byte_view = x.content_byte_view;
            self.ast.vardefs[v].slot_ref = self.ast.vardefs[v].slot_ref || x.slot_ref;
            self.note_fact(v, 0);
        }
    }

    pub fn note_exit(&mut self, tf: usize, added: Option<&OuterExit>) {
        if !self.reachable || self.frames[tf].exits.is_none() {
            return;
        }
        // The deferred statements of every scope it leaves run first.
        let undo = self.leave_defers(self.frames[tf].scopebase);
        self.note_exit_now(tf, added);
        for (v, a, m) in undo.into_iter().rev() {
            self.ast.vardefs[v].assigned = a;
            self.ast.vardefs[v].maybe_assigned = m;
        }
    }

    fn note_exit_now(&mut self, tf: usize, added: Option<&OuterExit>) {
        let isassigned = |tc: &Self, v: VarDefId| -> bool {
            tc.ast.vardefs[v].assigned || added.is_some_and(|a| a.assigned.contains(&v))
        };
        let maybe = |tc: &Self, v: VarDefId| -> bool {
            tc.ast.vardefs[v].maybe_assigned || added.is_some_and(|a| a.maybe_assigned.contains(&v))
        };

        let target = self.frames[tf].spec.unwrap();
        let mut e = self.frames[tf].exits.take().unwrap();
        let e_vars = e.vars.clone();
        for i in 0..e.vars.len() {
            let v = e.vars[i];
            e.assigned[i] = (!e.reached || e.assigned[i]) && isassigned(self, v);
            e.maybeassigned[i] = (e.reached && e.maybeassigned[i]) || maybe(self, v);
        }
        e.reached = true;
        self.frames[tf].exits = Some(e);

        for k in (tf + 1)..self.frames.len() {
            let Some(mine) = &self.frames[k].exits else {
                continue;
            };
            let mut x_assigned = Vec::new();
            let mut x_maybe_assigned = Vec::new();
            for &v in &e_vars {
                let Some(at) = mine.vars.iter().position(|&mv| mv == v) else {
                    continue;
                };
                if isassigned(self, v) {
                    x_assigned.push(v);
                }
                if maybe(self, v) && !mine.maybeonentry[at] {
                    x_maybe_assigned.push(v);
                }
            }
            let Some(k_spec) = self.frames[k].spec else {
                continue;
            };
            let mut known = false;
            for o in &mut self.ast.fnspecs[k_spec].outer_exits {
                if o.target != target {
                    continue;
                }
                o.assigned.retain(|v| x_assigned.contains(v));
                for v in x_maybe_assigned.clone() {
                    if !o.maybe_assigned.contains(&v) {
                        o.maybe_assigned.push(v);
                    }
                }
                known = true;
            }
            if !known {
                self.ast.fnspecs[k_spec].outer_exits.push(OuterExit {
                    target,
                    assigned: x_assigned,
                    maybe_assigned: x_maybe_assigned,
                });
            }
        }
    }

    pub fn replay_outer_exits(&mut self, spec: FnSpecId) {
        let outer_exits = self.ast.fnspecs[spec].outer_exits.clone();
        for x in &outer_exits {
            for i in (0..self.frames.len()).rev() {
                if self.frames[i].isfunval || self.frames[i].spec != Some(x.target) {
                    continue;
                }
                self.note_exit(i, Some(x));
                break;
            }
        }
    }

    pub fn share_cycle_env_reads(&mut self, head: FnSpecId) {
        let members = self.ast.fnspecs[head].cycle_members.clone();
        let mut all: Vec<EnvRead> = Vec::new();
        let add = |to: &mut Vec<EnvRead>, r: &EnvRead| {
            if !to.iter().any(|s| s.var == r.var) {
                to.push(r.clone());
            }
        };
        for &m in &members {
            let reads = self.ast.fnspecs[m].env_reads.clone();
            for r in &reads {
                let owner = self.ast.vardefs[r.var].owner_spec;
                if !members.iter().any(|&mem| Some(mem) == owner) {
                    add(&mut all, r);
                }
            }
        }
        for &m in &members {
            for r in &all {
                add(&mut self.ast.fnspecs[m].env_reads, r);
            }
        }
    }

    pub fn apply_callee_rebinds(&mut self, spec: FnSpecId) {
        let rec = self.record_of(spec);
        let Some(rec) = rec else {
            return;
        };
        let rebound = rec.rebound_optionals.clone();
        let caller = self.cur_real_frame().spec;
        for v in rebound {
            self.ast.vardefs[v].narrowed = None;
            if let Some(caller_spec) = caller
                && self.ast.vardefs[v].owner_spec != Some(caller_spec)
                && !self.ast.fnspecs[caller_spec]
                    .record
                    .rebound_optionals
                    .contains(&v)
            {
                self.ast.fnspecs[caller_spec]
                    .record
                    .rebound_optionals
                    .push(v);
            }
        }
    }
}

// Where a catch region (`with Abort` / `with Check` lowered to a catch,
// effects §3.3) may end: a point that may perform Check or Abort::abort
// ends the innermost region taking it there, and its handler runs from
// what may be assigned at that point (§4.4: an uninitialized `let` is
// assigned once on every path). A call may end any (its callee may
// perform either, past what this frame's check sees).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailKind {
    /// A call: every region around it.
    Any,
    /// An operation that may perform Check (§6.2, §6.3, §9.3): the
    /// innermost Check region, or, with none, the innermost Abort region
    /// (Check unhandled performs Abort::abort where it failed).
    Check,
    /// `abort` (§12): the innermost Abort region.
    Abort,
}

fn int_width(s: IntStorage) -> u32 {
    match s {
        IntStorage::I8 | IntStorage::U8 => 8,
        IntStorage::I16 | IntStorage::U16 => 16,
        IntStorage::I32 | IntStorage::U32 => 32,
        _ => 64,
    }
}

impl<'a> TypeCheck<'a> {
    /// Region function `sf`'s frame being entered or left: counts the
    /// catch regions on the stack, and seeds a catch handler's start with
    /// what its region may have assigned where it ended.
    pub fn enter_catch_frame(&mut self, sf: FnId, entering: bool) {
        let name = &self.ast.functions[sf].name;
        if self.ast.surface.catch_regions.contains_key(name) {
            if entering {
                self.catch.frames += 1;
                let name = name.clone();
                self.catch.fail.insert(name, Vec::new());
            } else {
                self.catch.frames -= 1;
            }
            return;
        }
        if !entering {
            return;
        }
        if let Some(region) = self.ast.surface.catch_handlers.get(name)
            && let Some(vs) = self.catch.fail.get(region)
        {
            for &v in vs {
                self.ast.vardefs[v].maybe_assigned = true;
            }
        }
    }

    /// A point of kind `k` here: each region it may end ends with what is
    /// assigned now.
    pub fn note_fail(&mut self, k: FailKind) {
        if self.catch.frames == 0 || !self.reachable {
            return;
        }
        let mut hits = Vec::new();
        let mut want = k;
        loop {
            let mut found = false;
            for i in (0..self.frames.len()).rev() {
                let Some(sf) = self.frames[i].sf else {
                    continue;
                };
                let Some(&is_check) = self
                    .ast
                    .surface
                    .catch_regions
                    .get(&self.ast.functions[sf].name)
                else {
                    continue;
                };
                let takes = match want {
                    FailKind::Any => true,
                    FailKind::Check => is_check,
                    FailKind::Abort => !is_check,
                };
                if takes {
                    hits.push(i);
                    found = true;
                    if want != FailKind::Any {
                        break;
                    }
                }
            }
            if !found && want == FailKind::Check {
                want = FailKind::Abort;
                continue;
            }
            break;
        }
        for tf in hits {
            let Some(sf) = self.frames[tf].sf else {
                continue;
            };
            if let Some(ex) = &self.frames[tf].exits {
                let maybe: Vec<VarDefId> = ex
                    .vars
                    .iter()
                    .copied()
                    .filter(|&v| self.ast.vardefs[v].maybe_assigned)
                    .collect();
                let name = self.ast.functions[sf].name.clone();
                let rec = self.catch.fail.entry(name).or_default();
                for v in maybe {
                    if !rec.contains(&v) {
                        rec.push(v);
                    }
                }
            }
        }
    }

    /// Whether `spec` is part of how a catch region is lowered (catch.rs):
    /// the region, a handler member (both checked where they are called,
    /// their points with them), or the runtime's catch frame.
    pub fn catch_machinery(&self, spec: FnSpecId) -> bool {
        let sf = &self.ast.functions[self.ast.fnspecs[spec].sf];
        self.ast.surface.catch_regions.contains_key(&sf.name)
            || self.ast.surface.catch_handlers.contains_key(&sf.name)
            || (sf.ns == "platform"
                && (sf.name.starts_with("catch_") || sf.name.starts_with("caught_")))
    }

    /// The integer storage of a value of type `t` (through refinements and
    /// references), or None for any other type.
    fn int_of(&self, t: TypeId) -> Option<IntStorage> {
        let mut t = t;
        for _ in 0..16 {
            match &self.ast.types[t].kind {
                TypeKind::Refined { base, .. } => t = *base,
                TypeKind::Ref { sub, .. } => t = *sub,
                TypeKind::PrimInt(s) => return Some(*s),
                _ => return None,
            }
        }
        None
    }

    /// Whether arithmetic at type `t` may perform Check (§6.2): signed
    /// `+ - *` and unary `-` overflow, `/` and `%` divide by zero (or
    /// overflow at `T.min / -1`). Unsigned arithmetic wraps; floats check
    /// nothing. An index or bound type (§3.11), or any other, may.
    pub fn arith_checks(&self, t: Option<TypeId>, div: bool) -> bool {
        let Some(t) = t else {
            return true;
        };
        if self.ast.types[t].ix.is_some() {
            return true;
        }
        let mut b = t;
        for _ in 0..16 {
            match &self.ast.types[b].kind {
                TypeKind::Refined { base, .. } => b = *base,
                TypeKind::Ref { sub, .. } => b = *sub,
                _ => break,
            }
        }
        match &self.ast.types[b].kind {
            TypeKind::PrimFloat { .. } => false,
            TypeKind::PrimInt(s) if self.ast.types[b].ix.is_none() => div || !s.is_unsigned(),
            _ => true,
        }
    }

    /// Whether binary or compound operator `op` at type `t` may perform
    /// Check: arithmetic only (§6.2: shift counts are masked; `&`, `|`,
    /// `^` and comparisons check nothing).
    pub fn op_checks(&self, op: TType, t: Option<TypeId>) -> bool {
        match op {
            TType::Plus
            | TType::Minus
            | TType::Mul
            | TType::PlusEq
            | TType::MinusEq
            | TType::MulEq => self.arith_checks(t, false),
            TType::Div | TType::Mod | TType::DivEq | TType::ModEq => self.arith_checks(t, true),
            _ => false,
        }
    }

    /// Whether `x as T` from `from` to `to` may perform Check (§6.3): a
    /// conversion to a float never does, nor one to an integer type that
    /// holds every value of `from`; an index or bound type checks against
    /// its array (§3.11).
    pub fn cast_checks(&self, from: Option<TypeId>, to: Option<TypeId>) -> bool {
        let (Some(from), Some(to)) = (from, to) else {
            return true;
        };
        if matches!(self.ast.types[to].kind, TypeKind::PrimFloat { .. }) {
            return false;
        }
        if self.ast.types[from].ix.is_some() || self.ast.types[to].ix.is_some() {
            return true;
        }
        let (Some(f), Some(t)) = (self.int_of(from), self.int_of(to)) else {
            return true;
        };
        if f == t {
            return false;
        }
        if f == IntStorage::Varint || t == IntStorage::Varint {
            return true;
        }
        let (fw, tw) = (int_width(f), int_width(t));
        if f.is_unsigned() == t.is_unsigned() {
            return tw < fw;
        }
        !(!t.is_unsigned() && tw > fw)
    }

    /// Whether storing a value of type `t` may perform Check: a limited
    /// array's capacity (§9.3), or a relative reference's offset (§3.9),
    /// anywhere in it.
    pub fn store_checks(&mut self, t: TypeId) -> bool {
        self.store_checks_at(t, 0)
    }

    fn store_checks_at(&mut self, t: TypeId, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        match self.ast.types[t].kind.clone() {
            TypeKind::Refined { base, .. } => self.store_checks_at(base, depth + 1),
            TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
            TypeKind::Array { akind, sub, .. } => {
                akind == ArrayKind::Limited || self.store_checks_at(sub, depth + 1)
            }
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                let runs = self.field_type_runs(t);
                runs.into_iter()
                    .flatten()
                    .flatten()
                    .any(|f| self.store_checks_at(f, depth + 1))
            }
            _ => false,
        }
    }

    /// Value node `n`, checked to `v`: the point it is.
    pub fn note_node_fail(&mut self, n: NodeId, v: &Val) {
        let checks = match &self.ast.nodes[n].kind {
            NodeKind::Index { .. } | NodeKind::SliceExpr { .. } => true,
            NodeKind::Binary { op, lhs, .. } => {
                v.ck == ConstKind::None && {
                    let t = self.ast.nodes[*lhs].expr_type.or(v.ty);
                    self.op_checks(*op, t)
                }
            }
            NodeKind::Unary {
                op: TType::Minus,
                expr,
            } => {
                v.ck == ConstKind::None
                    && !matches!(
                        self.ast.nodes[*expr].kind,
                        NodeKind::IntLit { .. } | NodeKind::FltLit { .. }
                    )
                    && self.arith_checks(v.ty, false)
            }
            NodeKind::AsCast {
                expr, unchecked, ..
            } => {
                !*unchecked
                    && v.ck == ConstKind::None
                    && self.cast_checks(self.ast.nodes[*expr].expr_type, v.ty)
            }
            _ => false,
        };
        if checks {
            self.note_fail(FailKind::Check);
        }
    }

    /// Assignment or `++`/`--` statement `a`, checked: the point it is (an
    /// indexed target's index, compound arithmetic, a store that may
    /// exceed a capacity; a whole local's first store is judged before it
    /// is assigned, by check_assign_body).
    pub fn note_assign_fail(&mut self, a: NodeId) {
        let (op, lhs) = match &self.ast.nodes[a].kind {
            NodeKind::Assign { op, lhs, .. } => (*op, *lhs),
            NodeKind::IncDec { lhs, .. } => (TType::PlusEq, *lhs),
            _ => return,
        };
        let lt = self.ast.nodes[lhs].expr_type;
        let mut indexed = false;
        let mut cur = lhs;
        loop {
            match &self.ast.nodes[cur].kind {
                NodeKind::Index { .. } | NodeKind::SliceExpr { .. } => {
                    indexed = true;
                    break;
                }
                NodeKind::Dot { obj, .. } => cur = *obj,
                _ => break,
            }
        }
        let checks = indexed
            || self.op_checks(op, lt)
            || (op == TType::Assign
                && !matches!(self.ast.nodes[lhs].kind, NodeKind::Ident { .. })
                && lt.is_some_and(|t| self.store_checks(t)));
        if checks {
            self.note_fail(FailKind::Check);
        }
    }
}
