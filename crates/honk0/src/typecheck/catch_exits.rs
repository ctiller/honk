//! Where a catch region (`with Abort` / `with Check` lowered to a catch,
//! effects §3.3) may end: a point that may perform Check or Abort::abort
//! ends the innermost region taking it there, and its handler runs from
//! what may be assigned at that point (§4.4: an uninitialized `let` is
//! assigned once on every path). A call may end any (its callee may
//! perform either, past what this frame's check sees).

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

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
                self.catch_frames += 1;
                let name = name.clone();
                self.catch_fail.insert(name, Vec::new());
            } else {
                self.catch_frames -= 1;
            }
            return;
        }
        if !entering {
            return;
        }
        if let Some(region) = self.ast.surface.catch_handlers.get(name)
            && let Some(vs) = self.catch_fail.get(region)
        {
            for &v in vs {
                self.ast.vardefs[v].maybe_assigned = true;
            }
        }
    }

    /// A point of kind `k` here: each region it may end ends with what is
    /// assigned now.
    pub fn note_fail(&mut self, k: FailKind) {
        if self.catch_frames == 0 || !self.reachable {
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
                let rec = self.catch_fail.entry(name).or_default();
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
