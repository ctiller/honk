use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::diag_subst::is_branch_construct;
use super::state::*;

impl<'a> TypeCheck<'a> {
    fn is_int_val(&mut self, x: &Val) -> bool {
        if let Some(t) = x.ty {
            let lt = self.load_type(t);
            self.ast.types[lt].is_int_t()
        } else {
            false
        }
    }

    fn flt_lit_val(&mut self, x: &Val) -> bool {
        self.lit_float(x) || self.is_int_val(x)
    }

    fn adapt_branch_val(&mut self, c: &Val, o: &Val, at: NodeId) -> bool {
        let (Some(ct), Some(ot)) = (c.ty, o.ty) else {
            return false;
        };
        if self.type_eq(ct, ot) {
            return false;
        }
        if matches!(self.ast.types[ot].kind, TypeKind::PrimFloat { .. }) {
            if !self.lit_float(c) || self.lit_float(o) {
                return false;
            }
            if is_f32(&self.ast.types[ot]) {
                self.rely_on_named(c, at);
            }
            return true;
        }
        let intlit_o = o.r#unsized || o.ck == ConstKind::Int || o.litint;
        if !matches!(self.ast.types[ot].kind, TypeKind::PrimInt(_))
            || !self.is_int_val(c)
            || intlit_o
        {
            return false;
        }
        if c.r#unsized {
            let line = self.ast.nodes[at].line;
            let no_idx = self.ast.no_index(ot);
            self.record_lit_adapt(c, no_idx, line);
            return true;
        }
        if let TypeKind::PrimInt(s) = self.ast.types[ot].kind
            && !Self::consts_fit(c, s)
        {
            return false;
        }
        self.rely_on_named(c, at);
        true
    }

    pub fn merge_vals(
        &mut self,
        a: &Val,
        areach: bool,
        b: &Val,
        breach: bool,
        at: NodeId,
        wantvalue: bool,
    ) -> Val {
        if !areach {
            return b.clone();
        }
        if !breach {
            return a.clone();
        }
        let mut v = Val::default();

        // Keep the probe open until the whole construct can be checked with
        // its sibling's element type; each branch still owns its temporary.
        let empty_sibling = if self.is_untyped_empty_array(a.ty) {
            b.ty
        } else if self.is_untyped_empty_array(b.ty) {
            a.ty
        } else {
            None
        };
        if let Some(t) = empty_sibling
            && !self.is_untyped_empty_array(Some(t))
            && matches!(
                self.ast.types[t].kind,
                TypeKind::Array { .. } | TypeKind::Slice { .. }
            )
        {
            v.ty = Some(match self.ast.types[t].kind {
                TypeKind::Array {
                    sub,
                    akind: ArrayKind::Fixed,
                    ..
                } if self.array_size(t) != 0 => {
                    self.ast
                        .array_of(sub, ArrayKind::Var, self.ast.nodes[at].line, 0)
                }
                _ => t,
            });
        } else if let (Some((alo, ahi)), Some((blo, bhi))) =
            (Self::int_consts(a), Self::int_consts(b))
        {
            self.rely_on_named(a, at);
            self.rely_on_named(b, at);
            v.ty = if self.type_eq(a.ty.unwrap(), b.ty.unwrap()) {
                a.ty
            } else {
                Some(self.ast.int_types[IntStorage::I64 as usize])
            };
            v.litint = true;
            v.litlo = alo.min(blo);
            v.lithi = ahi.max(bhi);
            v.nonneg = v.litlo >= 0;
        } else if self.flt_lit_val(a)
            && self.flt_lit_val(b)
            && (self.lit_float(a) || self.lit_float(b))
        {
            v.ty = if !self.lit_float(a) {
                b.ty
            } else if !self.lit_float(b) {
                a.ty
            } else {
                self.unify_branch(a.ty, b.ty, at, wantvalue)
            };
            v.litfloat = true;
            if a.constfrom.is_some() && b.constfrom.is_some() {
                self.rely_on_named(b, at);
            }
            v.constfrom = if a.constfrom.is_some() {
                a.constfrom
            } else {
                b.constfrom
            };
        } else if self.adapt_branch_val(a, b, at) {
            v.ty = Some(self.ast.no_index(b.ty.unwrap()));
        } else if self.adapt_branch_val(b, a, at) {
            v.ty = Some(self.ast.no_index(a.ty.unwrap()));
        } else {
            v.ty = self.unify_branch(a.ty, b.ty, at, wantvalue);
        }

        if a.holderset || b.holderset {
            v.holderset = true;
            v.contents = self.contents_of(a);
            let b_contents = self.contents_of(b);
            v.contents.add_roots(&b_contents);
        }
        v.isnull = a.isnull && b.isnull;
        v.emptyarr = a.emptyarr && b.emptyarr;
        if a.litelems && b.litelems && self.type_eq(a.ty.unwrap(), b.ty.unwrap()) && v.ty == a.ty {
            v.litelems = true;
            v.litlo = a.litlo.min(b.litlo);
            v.lithi = a.lithi.max(b.lithi);
        }
        v.storagebranches = a.storagebranches && b.storagebranches;
        v.isvarint = a.isvarint && b.isvarint;
        v.implicitcopy = a.implicitcopy.or(b.implicitcopy);
        v.refcopies = a.refcopies.clone();
        v.refcopies.extend_from_slice(&b.refcopies);

        v.take_alts(&a.prov.roots);
        v.add_roots(&b.prov.roots);
        v.prov.writable = a.prov.writable && b.prov.writable;
        v.prov.const_path = a.prov.const_path || b.prov.const_path;
        v.prov.reusable = a.prov.reusable & b.prov.reusable;
        v.prov.byte_view = a.prov.byte_view || b.prov.byte_view;
        v.prov.fresh_view = a.prov.fresh_view || b.prov.fresh_view;
        v
    }

    pub fn join_branches(
        &mut self,
        (a, areach): (&Val, bool),
        (b, breach): (&Val, bool),
        at: NodeId,
        wantvalue: bool,
        onjoin: bool,
    ) -> Val {
        if !areach {
            return b.clone();
        }
        if !breach {
            return a.clone();
        }

        let elem = |tc: &Self, x: &Val| -> Option<TypeId> {
            let t = x.ty?;
            match tc.ast.types[t].kind {
                TypeKind::Slice { sub } => Some(sub),
                TypeKind::Array { sub, .. } => Some(sub),
                _ => None,
            }
        };

        let isslice = |tc: &Self, x: &Val| -> bool {
            x.ty.is_some_and(|t| matches!(tc.ast.types[t].kind, TypeKind::Slice { .. }))
                && !x.joinslice
        };

        let ea = elem(self, a);
        let eb = elem(self, b);
        let mut joins = onjoin
            && wantvalue
            && ea.is_some()
            && eb.is_some()
            && self.type_eq(ea.unwrap(), eb.unwrap());

        if joins
            && !a.joinslice
            && !b.joinslice
            && isslice(self, a) == isslice(self, b)
            && (isslice(self, a) || self.type_eq(a.ty.unwrap(), b.ty.unwrap()))
        {
            joins = false;
        }

        if !joins {
            self.no_array_join(a);
            self.no_array_join(b);
            return self.merge_vals(a, areach, b, breach, at, wantvalue);
        }

        let mut v = Val::default();
        let line = self.ast.nodes[at].line;
        v.ty = Some(self.ast.slice_of(ea.unwrap(), line));

        let readonly = |tc: &Self, x: &Val| -> bool {
            if let Some(t) = x.ty {
                if matches!(tc.ast.types[t].kind, TypeKind::Slice { .. }) {
                    tc.ast.types[t].cq
                } else {
                    !x.prov.writable
                }
            } else {
                !x.prov.writable
            }
        };
        let is_ro = readonly(self, a) || readonly(self, b);
        self.ast.types[v.ty.unwrap()].cq = is_ro;
        v.joinslice = true;
        v.joinhasslice = a.joinhasslice || b.joinhasslice || isslice(self, a) || isslice(self, b);

        if a.joinslice || b.joinslice {
            let j = if a.joinslice && !a.joinhasslice { a } else { b };
            v.joinat = j.joinat;
            v.joina = j.joina;
            v.joinb = j.joinb;
        } else {
            v.joinat = Some(at);
            v.joina = a.ty;
            v.joinb = b.ty;
        }
        v
    }

    pub fn cycle_storable(&self, r: Option<VarDefId>) -> bool {
        let spec = self.cur_real_frame().spec;
        let Some(rid) = r else { return true };
        let vd = &self.ast.vardefs[rid];
        if vd.is_global || vd.pool_class {
            return true;
        }
        if let Some(osp) = vd.owner_spec
            && osp != spec.unwrap_or(usize::MAX)
            && !self.ast.fnspecs[osp].in_cycle
            && !self.fn_is_rec(self.ast.fnspecs[osp].sf)
        {
            return true;
        }
        false
    }

    pub fn cycle_storable_roots(&self, r: &Roots) -> bool {
        r.all(|a| self.cycle_storable(a.root))
    }

    pub fn check_branch_root(&mut self, v: &Val, depth: i32, at: NodeId, construct: &str) {
        let Some(t) = v.ty else { return };
        if v.isnull {
            return;
        }
        let isrs = is_ref_or_slice(&self.ast.types[t]);
        if !isrs && !self.holds_plain_ref(t) {
            return;
        }
        let roots = if isrs {
            v.prov.roots.clone()
        } else {
            self.contents_of(v)
        };
        for a in roots.alts {
            let Some(root) = a.root else { continue };
            if root == self.temproot
                || self.depth(Some(root)) <= depth + if self.is_temp(Some(root)) { 1 } else { 0 }
            {
                continue;
            }
            let what = if !isrs {
                "holds references"
            } else if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                "is a slice"
            } else {
                "is a reference"
            };
            if self.is_temp(Some(root)) {
                let slice_hint = if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                    ", or, where every branch makes a new array of one type, slice the whole construct: `(if c { a } else { b })[..]`"
                } else {
                    ""
                };
                let byte_hint = if let TypeKind::Slice { sub } = self.ast.types[t].kind
                    && is_u8(&self.ast.types[sub])
                {
                    "; for byte-string branches (including mixed literals and builders), declare an explicitly owned result: `let text: u8[>..] = if c { a } else { b };`"
                } else {
                    ""
                };
                self.error(at, format!(
                    "the {construct}'s value {what} rooted at a temporary, which does not outlive it (§9.2): a temporary lasts until the end of its statement, or of the block whose final expression made it; make the value in a variable before the statement{slice_hint}{byte_hint}"
                ));
            }
            let r_name = &self.ast.vardefs[root].name;
            self.error(at, format!("the {construct}'s value {what} rooted at {r_name}, which does not outlive it (§9.2)"));
        }
    }

    pub fn temp_copy(&mut self, v: impl std::borrow::Borrow<Val>) -> Val {
        let mut v = v.borrow().clone();
        // Branches that each name storage bind by reference at a reference
        // destination (§4.1); anywhere else naming non-fixed storage is the
        // implicit-copy error.
        if let Some(vt) = v.ty
            && self.class_of(vt) == SizeClass::Root
            && !v.storagebranches
        {
            let line = self.ast.types[vt].line;
            self.error_line(line, "root owners cannot be copied into a temporary");
        }
        let Some(vt) = v.ty else { return v };
        if v.isnull
            || matches!(
                self.ast.types[vt].kind,
                TypeKind::Ref { .. } | TypeKind::Void | TypeKind::Fn { .. }
            )
        {
            return v;
        }
        if matches!(self.ast.types[vt].kind, TypeKind::Slice { .. }) {
            v.lvalue = false;
            v.slot = Prov::default();
            v.hasslot = false;
            return v;
        }
        if !v.holderset && self.holds_plain_ref(vt) {
            v.contents = self.held_at(&v.prov.roots, false);
            v.holderfrom = self.holder_source(&v.prov.roots);
            v.holderset = true;
        }
        let tr = self.temp_root();
        v.set(Some(tr), false, None, false);
        v.prov.reached = None;
        v.lvalue = false;
        v.prov.writable = false;
        v
    }

    pub fn retype_branches(&mut self, x: NodeId, t: TypeId) {
        match self.ast.nodes[x].kind {
            NodeKind::Block { .. } => {
                let tail = match self.ast.nodes[x].kind {
                    NodeKind::Block { tail, .. } => tail,
                    _ => unreachable!(),
                };
                if let Some(mut tail_node) = tail
                    && self.ast.nodes[x]
                        .expr_type
                        .is_some_and(|et| !matches!(self.ast.types[et].kind, TypeKind::Void))
                {
                    self.ast.nodes[x].expr_type = Some(t);
                    self.retype_branch(&mut tail_node, t);
                    if let NodeKind::Block { ref mut tail, .. } = self.ast.nodes[x].kind {
                        *tail = Some(tail_node);
                    }
                }
            }
            NodeKind::EarlyBlock(body) => {
                self.retype_branches(body, t);
                let breaks = self.ast.nodes[x].breaks.clone();
                for br in breaks {
                    if let NodeKind::Break(Some(mut val)) = self.ast.nodes[br].kind {
                        self.retype_branch(&mut val, t);
                        if let NodeKind::Break(Some(ref mut v_slot)) = self.ast.nodes[br].kind {
                            *v_slot = val;
                        }
                    }
                }
            }
            NodeKind::LoopExpr { .. } => {
                let breaks = self.ast.nodes[x].breaks.clone();
                for br in breaks {
                    if let NodeKind::Break(Some(mut val)) = self.ast.nodes[br].kind {
                        self.retype_branch(&mut val, t);
                        if let NodeKind::Break(Some(ref mut v_slot)) = self.ast.nodes[br].kind {
                            *v_slot = val;
                        }
                    }
                }
            }
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.retype_branches(then_b, t);
                if let Some(mut eb) = else_b {
                    self.retype_branch(&mut eb, t);
                    if let NodeKind::IfExpr { ref mut else_b, .. } = self.ast.nodes[x].kind {
                        *else_b = Some(eb);
                    }
                }
            }
            NodeKind::MatchExpr { .. } => {
                let mut arms = match &self.ast.nodes[x].kind {
                    NodeKind::MatchExpr { arms, .. } => arms.clone(),
                    _ => unreachable!(),
                };
                for arm in &mut arms {
                    if let Some(mut b) = arm.body {
                        self.retype_branch(&mut b, t);
                        arm.body = Some(b);
                    }
                }
                if let NodeKind::MatchExpr {
                    arms: ref mut dst_arms,
                    ..
                } = self.ast.nodes[x].kind
                {
                    *dst_arms = arms;
                }
            }
            _ => {}
        }
    }

    pub fn retype_branch(&mut self, n: &mut NodeId, t: TypeId) {
        let node_id = *n;
        let Some(et) = self.ast.nodes[node_id].expr_type else {
            return;
        };
        if matches!(self.ast.types[et].kind, TypeKind::Void) {
            return;
        }
        if is_branch_construct(self.ast, node_id) {
            self.ast.nodes[node_id].expr_type = Some(t);
            self.retype_branches(node_id, t);
            return;
        }
        let nt = self.load_type(et);
        if self.type_eq(nt, t) {
            return;
        }
        let is_flex = self.ast.nodes[node_id].flex_int;
        if is_int_t(&self.ast.types[nt])
            && matches!(self.ast.types[t].kind, TypeKind::PrimFloat { .. })
        {
            self.to_float(n, nt, t);
        } else if is_int_t(&self.ast.types[t]) && is_flex {
            self.retype_flex_int(node_id, t);
        } else if is_int_t(&self.ast.types[nt]) && is_int_t(&self.ast.types[t]) {
            let TypeKind::PrimInt(ns) = self.ast.types[nt].kind else {
                unreachable!()
            };
            let TypeKind::PrimInt(ts) = self.ast.types[t].kind else {
                unreachable!()
            };
            let impl_int = ns != IntStorage::Varint
                && ts != IntStorage::Varint
                && (ns == ts
                    || (int_bits(ns) < int_bits(ts) && (!is_unsigned(ts) || is_unsigned(ns))));
            if !impl_int {
                self.ast.nodes[node_id].expr_type = Some(t);
            }
        } else if matches!(self.ast.types[nt].kind, TypeKind::PrimFloat { .. })
            && is_f32(&self.ast.types[t])
        {
            self.retype_flex(n, t);
        }
    }

    pub fn check_join<F: FnMut(&mut Self, Option<TypeId>) -> Val>(
        &mut self,
        x: NodeId,
        expected: Option<TypeId>,
        mut check: F,
    ) -> Val {
        if expected.is_some_and(|e| !matches!(self.ast.types[e].kind, TypeKind::Void))
            || self.joinpath == Some(x)
        {
            return check(self, expected);
        }
        let entry = self.save_flow();
        let warnbase = self.cur.pendingwarnings.len();
        let growbase = self.cur.growlog.len();
        self.cur.joinprobes += 1;
        let saved_joinpath = self.joinpath;
        self.joinpath = Some(x);
        let v = check(self, expected);
        self.joinpath = saved_joinpath;
        self.cur.joinprobes -= 1;

        // Recheck unresolved literals and defaulted calls with sibling context.
        if let Some(t) = self.sibling_context(x, v.ty) {
            self.restore_flow(&entry);
            self.cur.pendingwarnings.truncate(warnbase);
            self.cur.growlog.truncate(growbase);
            return check(self, Some(t));
        }

        if v.joinslice && !v.joinhasslice {
            if self.argpath != Some(x) {
                self.no_array_join(&v);
            }
            if !self.warnings_held() {
                self.flush_warnings();
            }
            return v;
        }
        if v.joinslice {
            self.restore_flow(&entry);
            self.cur.pendingwarnings.truncate(warnbase);
            self.cur.growlog.truncate(growbase);
            let saved_dst = std::mem::take(&mut self.curdst);
            let saved_slot = self.constslot;
            self.constslot = false;
            let res = check(self, v.ty);
            self.constslot = saved_slot;
            self.curdst = saved_dst;
            return res;
        }
        if !self.warnings_held() {
            self.flush_warnings();
        }
        if let Some(ic) = v.implicitcopy
            && self.argpath != Some(x)
        {
            self.implicit_copy_error(ic);
        }
        if let Some(vt) = v.ty
            && (is_int_t(&self.ast.types[vt])
                || matches!(self.ast.types[vt].kind, TypeKind::PrimFloat { .. }))
        {
            self.retype_branches(x, vt);
        }
        self.temp_copy(v)
    }

    /// Context supplied by siblings to empty arrays or defaulted calls.
    fn sibling_context(&self, x: NodeId, joined: Option<TypeId>) -> Option<TypeId> {
        let mut tails = Vec::new();
        self.branch_tails(x, &mut tails);
        if tails
            .iter()
            .any(|&t| self.is_untyped_empty_array(self.ast.nodes[t].expr_type))
            && joined.is_some_and(|t| !self.is_untyped_empty_array(Some(t)))
        {
            return joined;
        }
        let defaulted = |n: NodeId| self.defaulted_calls.contains(&n);
        if !tails.iter().any(|&t| defaulted(t)) {
            return None;
        }
        tails.into_iter().filter(|&t| !defaulted(t)).find_map(|t| {
            let ty = self.ast.nodes[t].expr_type?;
            let ty = self.ast.types[ty].ref_sub().unwrap_or(ty);
            (!matches!(self.ast.types[ty].kind, TypeKind::Void)).then_some(ty)
        })
    }

    fn branch_tails(&self, x: NodeId, out: &mut Vec<NodeId>) {
        match &self.ast.nodes[x].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.branch_tails(*then_b, out);
                if let Some(e) = else_b {
                    self.branch_tails(*e, out);
                }
            }
            NodeKind::MatchExpr { arms, .. } => {
                for b in arms.iter().filter_map(|a| a.body) {
                    self.branch_tails(b, out);
                }
            }
            NodeKind::Block { tail: Some(t), .. } => self.branch_tails(*t, out),
            NodeKind::Block { .. } => {}
            _ => out.push(x),
        }
    }

    pub fn check_if(&mut self, x: NodeId, expected: Option<TypeId>, wantvalue: bool) -> Val {
        let (cond, thenb, elseb) = match self.ast.nodes[x].kind {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => (cond, then_b, else_b),
            _ => unreachable!(),
        };
        let onpath = self.argpath == Some(x);
        let onjoin = self.joinpath == Some(x);
        self.check_cond(cond);
        let entry = self.save_flow();
        self.narrow_cond(cond, true);

        let saved_arg = self.argpath;
        if onpath {
            self.argpath = Some(thenb);
        }
        let saved_join = self.joinpath;
        if onjoin {
            self.joinpath = Some(thenb);
        }
        let tv = self.check_block_val(thenb, expected, wantvalue);
        self.argpath = saved_arg;
        self.joinpath = saved_join;

        let aflow = self.save_flow();
        self.restore_flow(&entry);
        let mut ev = self.void_val();
        self.narrow_cond(cond, false);

        if let Some(eb) = elseb {
            let saved_arg = self.argpath;
            if onpath {
                self.argpath = Some(eb);
            }
            let saved_join = self.joinpath;
            if onjoin {
                self.joinpath = Some(eb);
            }
            if matches!(self.ast.nodes[eb].kind, NodeKind::IfExpr { .. }) {
                let pushed_eb = self.descend(eb);
                ev = self.check_if(eb, expected, wantvalue);
                if pushed_eb {
                    self.ascend(eb);
                }
            } else {
                ev = self.check_block_val(eb, expected, wantvalue);
            }
            self.argpath = saved_arg;
            self.joinpath = saved_join;
        } else if wantvalue {
            self.error(x, "an if used as a value requires an else branch");
        }
        if let Some(eb) = elseb {
            self.ast.nodes[eb].expr_type = Some(ev.ty.unwrap_or(self.ast.void_type));
        }
        let bflow = self.save_flow();

        let mut last = None;
        if let Some(bp) = self.blockpos.last()
            && let NodeKind::Block {
                ref stmts, tail, ..
            } = self.ast.nodes[bp.block].kind
        {
            last = tail.or_else(|| stmts.last().copied());
        }
        let is_flat = last == Some(x) && elseb.is_some() && entry.reachable && !bflow.reachable;
        self.ast.nodes[x].flat = is_flat;
        self.restore_flow(&entry);
        self.merge_flow(&aflow, &bflow);
        if !wantvalue {
            return self.void_val();
        }
        let v = self.join_branches(
            (&tv, aflow.reachable),
            (&ev, bflow.reachable),
            x,
            wantvalue,
            onjoin,
        );
        if onjoin { v } else { self.temp_copy(v) }
    }

    pub fn check_block_val(&mut self, b: NodeId, expected: Option<TypeId>, wantvalue: bool) -> Val {
        self.check_pool_installation(b);
        let expansion_boundary = self.ast.nodes[b].expansion_boundary;
        let onpath = self.argpath == Some(b);
        let onjoin = self.joinpath == Some(b);
        self.push_scope(
            if expansion_boundary {
                ScopeKind::Expansion
            } else {
                ScopeKind::Plain
            },
            None,
        );
        self.blockpos.push(BlockPos {
            block: b,
            idx: 0,
            scopeidx: self.scopes.len() - 1,
        });
        self.check_stmts(b);
        let mut v = self.void_val();
        let mut final_tail = match &self.ast.nodes[b].kind {
            NodeKind::Block { tail, .. } => *tail,
            _ => unreachable!(),
        };
        if let Some(mut t_node) = final_tail {
            if wantvalue {
                let saved_arg = self.argpath;
                if onpath {
                    self.argpath = Some(t_node);
                }
                let saved_join = self.joinpath;
                if onjoin {
                    self.joinpath = Some(t_node);
                }
                let copies = self.copies_branch(expected);
                v = self.check_value(&mut t_node, expected, false, copies, false);
                if let NodeKind::Block {
                    tail: ref mut dst_tail,
                    ..
                } = self.ast.nodes[b].kind
                {
                    *dst_tail = Some(t_node);
                }
                final_tail = Some(t_node);
                self.argpath = saved_arg;
                self.joinpath = saved_join;
            } else {
                self.check_stmt_expr(t_node);
            }
        } else if wantvalue
            && self.reachable
            && expected.is_some_and(|e| !matches!(self.ast.types[e].kind, TypeKind::Void))
        {
            self.error(b, "block used as a value must end in an expression");
        }
        if !self.reachable {
            v.ty = None;
        }
        self.check_pool_destination(v.ty, self.cur_depth() - 1, b);
        self.blockpos.pop();
        self.pop_scope();
        if let Some(t_node) = final_tail {
            self.check_branch_root(&v, self.cur_depth(), t_node, "block");
        }
        self.ast.nodes[b].expr_type = Some(v.ty.unwrap_or(self.ast.void_type));
        v
    }
}
