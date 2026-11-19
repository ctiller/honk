use crate::ast::*;
use crate::dump::dump_node;
use crate::token::{ArrayKind, IntStorage};

use super::diag_subst::is_branch_construct;
use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn mark_class_copy(&self, v: &mut Val) {
        if !self.is_class_root(v.holderfrom) {
            return;
        }
        for a in &mut v.contents.alts {
            if a.root == v.holderfrom {
                a.classread = true;
            }
        }
    }

    pub fn add_contents(
        &mut self,
        x: VarDefId,
        a: &RootAlt,
        classread: bool,
        src: Option<VarDefId>,
    ) {
        let held = a.classread || (classread && src == a.root);
        let added = self.ast.vardefs[x].contents.add_alt(RootAlt {
            root: a.root,
            exact: a.exact,
            from: a.from,
            slotread: a.slotread,
            classread: held,
            projected: false,
        });
        if added {
            let floor = self.activation_floor(a.root);
            self.note_fact(x, floor);
        }
    }

    pub fn add_binding(&mut self, vd: VarDefId, rv: &Roots) -> bool {
        let mut changed = rv.unknown && !self.ast.vardefs[vd].ref_prov.roots.unknown;
        self.ast.vardefs[vd].ref_prov.roots.unknown |= rv.unknown;
        let mut floor = if changed { 0 } else { self.scopes.len() };
        for a in &rv.alts {
            if !self.ast.vardefs[vd].ref_prov.roots.add_alt(*a) {
                continue;
            }
            changed = true;
            floor = floor.min(self.activation_floor(a.root));
        }
        if changed {
            self.note_fact(vd, floor);
        }
        changed
    }

    pub fn store_source(&self, src: Option<VarDefId>) -> Option<VarDefId> {
        let s = src?;
        if self.is_temp(Some(s)) {
            return None;
        }
        if let Some(st) = self.ast.vardefs[s].ty
            && self.ast.types[st].is_ref_or_slice()
            && !self.ast.vardefs[s].is_global
        {
            return None;
        }
        Some(s)
    }

    pub fn check_v(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let pushed = self.descend(n);
        let cyclecalls = self.frames.last().map_or(0, |f| f.cyclecalls);
        let reachable = self.reachable;
        let v = self.check_node(n, expected);
        self.ast.nodes[n].no_value = reachable && !self.reachable;
        if v.ty == Some(self.fntype)
            && !matches!(
                self.ast.nodes[n].kind,
                NodeKind::Ident { .. } | NodeKind::FunVal { .. }
            )
        {
            // (an `if` or a `match` names its offending leaf)
            let at = match self.ast.nodes[n].kind {
                NodeKind::IfExpr { .. } | NodeKind::MatchExpr { .. } => {
                    self.bad_fn_leaf(n).unwrap_or(n)
                }
                _ => n,
            };
            self.error(
                at,
                "a function value must be a function name or block literal (§7.6); evaluate runtime expressions separately",
            );
        }
        self.note_temp(n, &v, cyclecalls);
        if let Some(at) = self.ast.nodes[n].excl_at {
            self.excl_lend_conflicts(n, at);
            // (A lend through a path needs the right its references grant.)
            if matches!(self.ast.nodes[self.lent(n)].kind, NodeKind::Dot { .. }) {
                self.check_shrink_right_at(at, n);
            }
        }
        self.record_val(n, &v);
        if pushed {
            self.ascend(n);
        }
        if let Some(vt) = v.ty
            && self.mentions_unknown(vt)
        {
            self.abandon();
        }
        v
    }

    /// The first branch leaf of `x` that is neither a function name nor a
    /// block literal; a block with statements is itself a leaf.
    fn bad_fn_leaf(&self, x: NodeId) -> Option<NodeId> {
        match &self.ast.nodes[x].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => self
                .bad_fn_leaf(*then_b)
                .or_else(|| else_b.and_then(|e| self.bad_fn_leaf(e))),
            NodeKind::MatchExpr { arms, .. } => arms
                .iter()
                .filter_map(|a| a.body)
                .find_map(|b| self.bad_fn_leaf(b)),
            NodeKind::Block {
                stmts,
                tail: Some(t),
                ..
            } if stmts.is_empty() => self.bad_fn_leaf(*t),
            NodeKind::Ident { .. } | NodeKind::FunVal { .. } => None,
            _ => Some(x),
        }
    }

    pub fn mentions_unknown(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Struct { st, args, .. } => {
                self.ast.structs[*st].unknown || args.iter().any(|&a| self.mentions_unknown(a))
            }
            TypeKind::Enum { args, .. } => args.iter().any(|&a| self.mentions_unknown(a)),
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
                self.mentions_unknown(*sub)
            }
            TypeKind::Variant { adt, .. } => self.mentions_unknown(*adt),
            TypeKind::Fn { args, rets, .. } => {
                args.iter().any(|&a| self.mentions_unknown(a))
                    || rets.iter().any(|&r| self.mentions_unknown(r))
            }
            _ => false,
        }
    }

    pub fn lacks_by_error(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Struct { st, .. } => self.ast.structs[*st].broken,
            TypeKind::Enum { en, .. } => self.ast.enums[*en].broken,
            TypeKind::Variant { adt, .. } => {
                if let TypeKind::Enum { en, .. } = self.ast.types[*adt].kind {
                    self.ast.enums[en].broken
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub fn decayed_type(&mut self, v: &Val) -> Option<TypeId> {
        let vt = v.ty?;
        if self.ast.types[vt].is_plain_ref()
            && let TypeKind::Ref { sub, .. } = self.ast.types[vt].kind
        {
            return Some(self.load_type(sub));
        }
        Some(vt)
    }

    pub fn require_copyable(&mut self, v: &Val, n: NodeId, dt: TypeId) {
        if self.class_of(dt) == SizeClass::Root
            && (v.lvalue || v.ty.is_some_and(|vt| self.ast.types[vt].is_plain_ref()))
        {
            self.error(n, "root owners cannot be copied; bind a reference instead");
        }
        if super::resources::is_linear(self.ast, dt) && self.owns_value_source(n) {
            return;
        }
        if self.implicit_copy(v, n, dt) {
            self.implicit_copy_error(n);
        }
    }

    pub fn ref_copy_warnings(&mut self, v: &Val) {
        let copies = v.refcopies.clone();
        for n in copies {
            self.ref_copy_warning(n);
        }
    }

    pub fn copies_branch(&self, dest: Option<TypeId>) -> bool {
        dest.is_none_or(|d| matches!(self.ast.types[d].kind, TypeKind::Void))
    }

    pub fn unref_for_value_param(&mut self, a: &mut NodeId, pt: TypeId) {
        let move_linear = super::resources::is_linear(self.ast, pt)
            && match self.ast.nodes[*a].kind {
                NodeKind::Unary { expr, .. } if self.ast.nodes[*a].synth => {
                    self.owns_value_source(expr)
                }
                _ => false,
            };
        if !matches!(self.ast.types[pt].kind, TypeKind::Slice { .. })
            && (matches!(self.ast.types[pt].kind, TypeKind::Ref { .. })
                || (self.class_of(pt) != SizeClass::Fixed && !move_linear))
        {
            return;
        }
        if let NodeKind::Unary { expr, .. } = self.ast.nodes[*a].kind
            && self.ast.nodes[*a].synth
        {
            *a = expr;
        }
    }

    pub fn check_arg(&mut self, n: &mut NodeId, expected: Option<TypeId>) -> Val {
        let saved = std::mem::replace(&mut self.constslot, false);
        let res = self.check_value(n, expected, true, false, false);
        self.constslot = saved;
        res
    }

    pub fn check_array_count(&mut self, n: NodeId, t: Option<TypeId>, count: i64) {
        let Some(tid) = t else {
            return;
        };
        let TypeKind::Array {
            akind,
            size_expr,
            len_storage,
            ..
        } = self.ast.types[tid].kind
        else {
            return;
        };
        let ls = match akind {
            ArrayKind::Var => len_storage.unwrap_or(IntStorage::U32),
            ArrayKind::Limited if size_expr.is_none() => IntStorage::U32,
            _ => IntStorage::U64,
        };
        if ls != IntStorage::Varint && int_bits(ls) < 64 && (count as u64) >= (1u64 << int_bits(ls))
        {
            let ts = self.type_str(tid);
            self.error(
                n,
                format!("array length {count} exceeds storage range of {ts}"),
            );
        }
    }

    pub fn void_if_bottom(&self, mut v: Val) -> Val {
        if v.ty.is_none() {
            v.ty = Some(self.ast.void_type);
        }
        v
    }

    pub fn lit_float(&self, v: &Val) -> bool {
        v.ty.is_some_and(|vt| matches!(self.ast.types[vt].kind, TypeKind::PrimFloat { .. }))
            && (v.ck == ConstKind::Flt || v.r#unsized || v.litfloat)
    }

    pub fn int_consts(v: &Val) -> Option<(i64, i64)> {
        if v.ck == ConstKind::Int && !v.uns {
            return Some((v.ival, v.ival));
        }
        if v.litint {
            return Some((v.litlo, v.lithi));
        }
        None
    }

    pub fn consts_fit(v: &Val, s: IntStorage) -> bool {
        Self::int_consts(v).is_some_and(|(lo, hi)| {
            fits_int_storage(lo, false, s) && fits_int_storage(hi, false, s)
        })
    }

    pub fn flex_consts(v: &Val) -> Option<(i64, i64)> {
        if v.flexint {
            return Some((v.litlo, v.lithi));
        }
        Self::int_consts(v)
    }

    pub fn flex_fits(v: &Val, s: IntStorage) -> bool {
        fits_int_storage(v.litlo, false, s) && fits_int_storage(v.lithi, false, s)
    }

    pub fn consts_no_fit(&self, v: &Val, t: TypeId) -> String {
        let ts = self.type_str(t);
        if v.notconst {
            return format!("~{} does not fit {ts}: {} does not", v.litlo, v.litlo);
        }
        if v.flexint && v.litlo == v.lithi {
            return format!("constant {} does not fit {ts}", v.litlo);
        }
        if v.flexint {
            return format!(
                "the constants {} to {} it is computed from do not all fit {ts}",
                v.litlo, v.lithi
            );
        }
        if !v.litint {
            return format!("constant {} does not fit {ts}", Self::const_str(v));
        }
        format!(
            "the branches' constants {} to {} do not all fit {ts}",
            v.litlo, v.lithi
        )
    }

    pub fn forget_cast_alt(&mut self, n: NodeId) {
        self.castalts.remove(&n);
        self.casttyped.remove(&n);
    }

    pub fn same_index(&self, a: TypeId, b: TypeId) -> bool {
        match (&self.ast.types[a].ix, &self.ast.types[b].ix) {
            (None, None) => true,
            (Some(ia), Some(ib)) => ia.arr == ib.arr && ia.upto == ib.upto,
            _ => false,
        }
    }

    pub fn same_num(&self, a: Option<TypeId>, b: Option<TypeId>) -> bool {
        let (Some(ta), Some(tb)) = (a, b) else {
            return false;
        };
        match (&self.ast.types[ta].kind, &self.ast.types[tb].kind) {
            (TypeKind::PrimInt(sa), TypeKind::PrimInt(sb)) => sa == sb && self.same_index(ta, tb),
            (TypeKind::PrimFloat { is_f32: fa }, TypeKind::PrimFloat { is_f32: fb }) => fa == fb,
            _ => false,
        }
    }

    pub fn no_array_join(&mut self, v: &Val) {
        if v.joinslice && !v.joinhasslice {
            let at = v.joinat.unwrap();
            let sa = self.type_str(v.joina.unwrap());
            let sb = self.type_str(v.joinb.unwrap());
            self.error(at, format!("branches have mismatched types: {sa} vs {sb}"));
        }
    }

    pub fn viewed_whole(&self, arg: NodeId, v: &Val, pt: TypeId) -> bool {
        matches!(self.ast.types[pt].kind, TypeKind::Slice { .. })
            && (v.emptyarr
                || ((v
                    .ty
                    .is_some_and(|vt| matches!(self.ast.types[vt].kind, TypeKind::Array { .. }))
                    || v.joinslice)
                    && is_branch_construct(self.ast, arg)))
    }

    pub fn cur_real_frame(&self) -> &Frame {
        let idx = self.real_frame_index();
        &self.frames[idx]
    }

    pub fn array_leaf(&self, mut t: TypeId) -> TypeId {
        while let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            t = sub;
        }
        t
    }

    pub fn view_class_of(&self, spec: FnSpecId, p: usize) -> Option<VarDefId> {
        let sp = &self.ast.fnspecs[spec];
        if p >= sp.views.len() {
            return None;
        }
        let cls = sp.views[p].cls;
        if cls <= 0 || (cls as usize) >= sp.class_roots.len() {
            return None;
        }
        let cr = sp.class_roots[cls as usize];
        if cr == usize::MAX { None } else { Some(cr) }
    }

    pub fn record_of(&self, spec: FnSpecId) -> Option<&FnRecord> {
        let sp = &self.ast.fnspecs[spec];
        if sp.in_progress {
            sp.prev.as_deref()
        } else {
            Some(&sp.record)
        }
    }

    pub fn slice_var_of(&self, r: Option<VarDefId>) -> Option<VarDefId> {
        let id = r?;
        let tid = self.ast.vardefs[id].ty?;
        if matches!(self.ast.types[tid].kind, TypeKind::Slice { .. }) {
            Some(id)
        } else {
            None
        }
    }

    pub fn shrink_roots_known(&self, roots: &Roots) -> bool {
        !roots.any(|a| a.root.is_none() || self.is_temp(a.root))
    }

    pub fn stored_later(&self, i: usize) -> bool {
        if i < self.callorder.base {
            return false;
        }
        let Some(origins) = &self.callorder.origins else {
            return false;
        };
        let k = i - self.callorder.base;
        if k >= origins.len() {
            return false;
        }
        let o = origins[k];
        o >= 0 && (o as usize) >= self.callorder.before
    }

    pub fn drop_kills(&mut self, container: Option<VarDefId>) {
        self.cur.kills.retain(|k| k.container != container);
    }

    pub fn may_point_wording(roots: &Roots, gs: VarDefId) -> bool {
        !(roots.alts.len() == 1 && roots.alts[0].root == Some(gs))
    }

    /// What a diagnostic calls the rendering call `c` (`print`, `str`,
    /// `format`): the interpolated literal, when that is what the source wrote.
    pub fn render_name(&self, c: NodeId, name: &'static str) -> &'static str {
        let surface = &self.ast.surface;
        let literal = match name {
            "print" => surface.fliteral_at.contains_key(&self.ast.nodes[c].line),
            "str" => surface.fliterals.contains(&c),
            _ => false,
        };
        if literal {
            "the interpolated literal"
        } else {
            name
        }
    }

    /// A builtin's receiver in a message: a local that only names a global
    /// (`let P .= Graph::nodes()`) is shown as the global, which is what the
    /// message's other parts call it.
    pub fn receiver_str(&self, n: NodeId, v: &Val) -> String {
        if matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) {
            if let Some(r) = v.root(&self.ast.vardefs)
                && (self.ast.vardefs[r].is_global || self.is_instance_storage(r))
            {
                return self.var_display(r);
            }
            if let Some(var) = self.ast.nodes[n].vdef {
                let shown = self.var_display(var);
                if shown != self.ast.vardefs[var].name {
                    return shown;
                }
            }
        }
        self.expr_str(n)
    }

    /// An instance's storage for a handler parameter one capability member
    /// returns: shown as that member (`Graph.nodes`).
    pub fn is_instance_storage(&self, v: VarDefId) -> bool {
        let d = &self.ast.vardefs[v];
        self.ast
            .surface
            .local_display
            .contains_key(&(d.line, d.name.clone()))
    }

    /// A variable's name as the source writes it.
    pub fn var_display(&self, v: VarDefId) -> String {
        let d = &self.ast.vardefs[v];
        self.ast
            .surface
            .local_display
            .get(&(d.line, d.name.clone()))
            .cloned()
            .unwrap_or_else(|| d.name.clone())
    }

    pub fn expr_str(&self, n: NodeId) -> String {
        let mut s = String::new();
        dump_node(self.ast, n, &mut s, 0, true);
        s
    }

    pub fn is_class_root(&self, v: Option<VarDefId>) -> bool {
        let Some(id) = v else {
            return false;
        };
        self.ast.vardefs[id].ty.is_none()
            && !self.ast.vardefs[id].is_global
            && !self.is_temp(Some(id))
    }

    pub fn outer_local(&self, v: VarDefId) -> bool {
        let d = self.depth(Some(v)) - 1;
        if d < 0 || (d as usize) >= self.scopes.len() {
            return false;
        }
        let vf = self.frame_of_scope(d as usize);
        self.frames[vf].spec == self.ast.vardefs[v].owner_spec
            && self.names_frame(self.frames.len() - 1, vf)
    }

    pub fn state_of(&self, fi: usize) -> &BodyState {
        let b = self.frames[fi].bodyidx;
        if b < self.outerbodies.len() {
            &self.outerbodies[b]
        } else {
            &self.cur
        }
    }

    /// An integer constant as written: every caller formats one that does
    /// not fit an integer type.
    pub fn const_str(v: &Val) -> String {
        if v.uns {
            (v.ival as u64).to_string()
        } else {
            v.ival.to_string()
        }
    }

    pub fn class_depth(&self, r: Option<VarDefId>) -> i32 {
        if self.is_temp(r) {
            self.cur_depth() + 1
        } else {
            self.depth(r)
        }
    }

    pub fn is_ref_or_slice(&self, t: TypeId) -> bool {
        self.ast.types[t].is_ref_or_slice()
    }

    pub fn is_optional(&self, t: TypeId) -> bool {
        self.ast.types[t].is_optional()
    }

    pub fn is_plain_ref(&self, t: TypeId) -> bool {
        self.ast.types[t].is_plain_ref()
    }

    pub fn is_int_t(&self, t: TypeId) -> bool {
        self.ast.types[t].is_int_t()
    }

    pub fn is_u8(&self, t: TypeId) -> bool {
        self.ast.types[t].is_u8()
    }

    pub fn is_f32(&self, t: TypeId) -> bool {
        self.ast.types[t].is_f32()
    }
}
