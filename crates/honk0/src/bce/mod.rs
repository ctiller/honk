pub mod domain;
pub mod global_inv;
pub mod inline_alias;
pub mod judge_cond;
pub mod kills_effects;
pub mod nodes_mark_expr;
pub mod nodes_stmt;
pub mod state;
pub mod walks_driver;
pub mod writes_steps;

pub use state::*;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

pub fn index_in_range_by_type(ast: &Ast, ix: NodeId) -> bool {
    let (obj, idx) = match &ast.nodes[ix].kind {
        NodeKind::Index { obj, idx } => (*obj, *idx),
        _ => return false,
    };
    let mut at = ast.nodes[obj].expr_type;
    if let Some(atid) = at
        && ast.types[atid].is_plain_ref()
    {
        at = ast.types[atid].ref_sub();
    }
    let Some(atid) = at else { return false };
    let n = match &ast.types[atid].kind {
        TypeKind::Array {
            akind: ArrayKind::Fixed,
            size,
            ..
        } if *size > 0 => *size,
        _ => return false,
    };
    if let NodeKind::IntLit {
        val, is_uns: false, ..
    } = ast.nodes[idx].kind
    {
        return val >= 0 && val < n;
    }
    let Some(it) = ast.nodes[idx].expr_type else {
        return false;
    };
    if !ast.types[it].is_int_t() {
        return false;
    }
    if let TypeKind::PrimInt(storage) = ast.types[it].kind {
        let (lo, hi) = int_range(storage);
        return lo >= 0 && hi < n;
    }
    false
}

impl<'a> Bce<'a> {
    pub fn checkfree_spans(&mut self) {
        for sf_idx in 0..self.ast.functions.len() {
            let sf = &self.ast.functions[sf_idx];
            if !sf.checkfree {
                continue;
            }
            let Some(body) = sf.body else { continue };
            let file = sf.line.file_idx;
            let lo = sf.line.line;
            let mut hi = lo;
            let mut stack = vec![body];
            while let Some(curr) = stack.pop() {
                let n = &self.ast.nodes[curr];
                if n.line.file_idx == file {
                    hi = hi.max(n.line.line);
                }
                crate::clone::children(self.ast, curr, |ch| stack.push(ch));
            }
            self.checkfree_spans.push(Span {
                sf: sf_idx,
                file,
                lo: (lo, 0),
                hi: (hi, usize::MAX),
                block: false,
            });
        }
        for &(sf, lo, hi) in &self.ast.surface.checkfree_blocks {
            self.checkfree_spans.push(Span {
                sf,
                file: lo.file_idx,
                lo: (lo.line, lo.col),
                hi: (hi.line, hi.col),
                block: true,
            });
        }
    }

    pub fn sat_add(a: i64, b: i64) -> i64 {
        if a == Self::INF || b == Self::INF {
            return Self::INF;
        }
        if b > 0 && a > Self::INF - 1 - b {
            return Self::INF;
        }
        if b < 0 && a < i64::MIN - b {
            return -Self::CCAP;
        }
        let r = a + b;
        if r < -Self::CCAP { -Self::CCAP } else { r }
    }

    pub fn sat_sub(a: i64, b: i64) -> i64 {
        if b == i64::MIN {
            return if a >= 0 {
                Self::INF
            } else {
                (a + i64::MAX) + 1
            };
        }
        Self::sat_add(a, -b)
    }

    pub fn small_off(c: i64) -> bool {
        c > -Self::OFF_CAP && c < Self::OFF_CAP
    }

    pub fn var_id(&mut self, v: VarDefId) -> i32 {
        if let Some(&id) = self.var_id.get(&v) {
            return id;
        }
        let id = self.var_of.len() as i32;
        self.var_id.insert(v, id);
        self.var_of.push(v);
        id
    }

    pub fn zero() -> Base {
        Base {
            kind: BaseKind::Zero,
            id: 0,
            g: 0,
        }
    }

    pub fn tmp_base(&mut self) -> Base {
        let id = self.next_tmp;
        self.next_tmp += 1;
        Base {
            kind: BaseKind::Tmp,
            id,
            g: 0,
        }
    }

    pub fn var_base(&mut self, v: VarDefId) -> Base {
        let id = self.var_id(v);
        Base {
            kind: BaseKind::Var,
            id,
            g: self.flow.vgen.get(id),
        }
    }

    pub fn var_base_for(&self, v: VarDefId) -> Base {
        let id = self.var_id.get(&v).copied().unwrap_or(0);
        Base {
            kind: BaseKind::Var,
            id,
            g: self.flow.vgen.get(id),
        }
    }

    pub fn len_base(&self, pid: i32) -> Base {
        Base {
            kind: BaseKind::Len,
            id: pid,
            g: self.flow.pgen.get(pid),
        }
    }

    pub fn add_fact_b(&mut self, l: Base, r: Base, mut c: i64) {
        if l == r || c >= Self::CCAP {
            return;
        }
        if c < -Self::CCAP {
            c = -Self::CCAP;
        }
        for f in &mut self.flow.facts {
            if f.l == l && f.r == r {
                if c < f.c {
                    f.c = c;
                }
                return;
            }
        }
        if self.flow.facts.len() >= Self::MAX_FACTS {
            self.flow.facts.remove(0);
        }
        self.flow.facts.push(Fact { l, r, c });
    }

    pub fn ult_of(&self, mut v: Option<VarDefId>, slot: bool) -> (UltKind, Option<VarDefId>) {
        for _ in 0..16 {
            let Some(vid) = v else {
                return (UltKind::Static, None);
            };
            let vd = &self.ast.vardefs[vid];
            let Some(tid) = vd.ty else {
                return (UltKind::Opaque, Some(vid));
            };
            let t = &self.ast.types[tid];
            if !t.is_ref_or_slice() || (slot && matches!(t.kind, TypeKind::Slice { .. })) {
                return (UltKind::Owned, Some(vid));
            }
            if !vd.ref_root_known || !vd.ref_prov.exact() {
                return (UltKind::Opaque, None);
            }
            v = vd.ref_prov.root(&self.ast.vardefs);
        }
        (UltKind::Opaque, None)
    }

    pub fn is_slice_ref(ast: &Ast, t: Option<TypeId>) -> bool {
        let Some(tid) = t else { return false };
        if let TypeKind::Ref { sub, .. } = ast.types[tid].kind {
            matches!(ast.types[sub].kind, TypeKind::Slice { .. })
        } else {
            false
        }
    }

    pub fn reads_stored_ref(ast: &Ast, cur: NodeId) -> bool {
        let is_ref =
            |t: Option<TypeId>| -> bool { t.is_some_and(|tid| ast.types[tid].is_ref_or_slice()) };
        if is_ref(ast.nodes[cur].expr_type) {
            return true;
        }
        let (obj, is_dot, is_idx) = match &ast.nodes[cur].kind {
            NodeKind::Dot { obj, .. } => (Some(*obj), true, false),
            NodeKind::Index { obj, .. } => (Some(*obj), false, true),
            _ => (None, false, false),
        };
        let Some(obj_id) = obj else { return false };
        let mut t = ast.nodes[obj_id].expr_type;
        if let Some(tid) = t
            && matches!(ast.types[tid].kind, TypeKind::Ref { .. })
        {
            t = ast.types[tid].ref_sub();
        }
        let Some(t_id) = t else { return false };
        if is_idx {
            return match &ast.types[t_id].kind {
                TypeKind::Array { sub, .. } => is_ref(Some(*sub)),
                TypeKind::Slice { sub } => is_ref(Some(*sub)),
                _ => false,
            };
        }
        if is_dot {
            let ft = Self::field_type_of(ast, cur);
            return ft.is_some_and(|ftid| {
                is_ref(Some(ftid)) || matches!(ast.types[ftid].kind, TypeKind::Generic { .. })
            });
        }
        false
    }

    pub fn field_type_of(ast: &Ast, d: NodeId) -> Option<TypeId> {
        let field_idx = ast.nodes[d].field_idx;
        if field_idx < 0 {
            return None;
        }
        let NodeKind::Dot { obj, .. } = ast.nodes[d].kind else {
            return None;
        };
        let mut t = ast.nodes[obj].expr_type?;
        if ast.types[t].is_plain_ref() {
            t = ast.types[t].ref_sub()?;
        }
        match &ast.types[t].kind {
            TypeKind::Struct { st, inst, .. } => {
                let fidx = field_idx as usize;
                if let Some(inst_id) = inst {
                    ast.structinsts[*inst_id]
                        .ftypes
                        .get(fidx)
                        .copied()
                        .flatten()
                } else {
                    ast.structs[*st].fields.get(fidx).and_then(|f| f.ty)
                }
            }
            TypeKind::Variant { adt, variant, .. } => {
                let fidx = field_idx as usize;
                let v_opt = *variant;
                if let TypeKind::Enum { en, inst, .. } = &ast.types[*adt].kind
                    && let Some(vi) = v_opt
                {
                    if let Some(inst_id) = inst
                        && let Some(vfts) = ast.enuminsts[*inst_id].vftypes.get(vi)
                    {
                        return vfts.get(fidx).copied().flatten();
                    }
                    return ast.enums[*en]
                        .variants
                        .get(vi)
                        .and_then(|v| v.fields.get(fidx))
                        .and_then(|f| f.ty);
                }
                None
            }
            _ => None,
        }
    }

    pub fn decl_cap(ast: &Ast, mut n: NodeId) -> i64 {
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = ast.nodes[n].kind
        {
            n = expr;
        }
        let mut t = match &ast.nodes[n].kind {
            NodeKind::Ident { .. } => ast.nodes[n].vdef.and_then(|v| ast.vardefs[v].ty),
            NodeKind::Dot { .. } => Self::field_type_of(ast, n),
            _ => None,
        };
        if let Some(tid) = t
            && let TypeKind::Ref { sub, .. } = ast.types[tid].kind
        {
            t = Some(sub);
        }
        let Some(tid) = t else { return -1 };
        if let TypeKind::Array {
            akind: ArrayKind::Limited,
            size,
            ..
        } = ast.types[tid].kind
        {
            size
        } else {
            -1
        }
    }

    pub fn place_for(
        &mut self,
        root: VarDefId,
        path: &[i32],
        mut t: Option<TypeId>,
        reads_ref: bool,
    ) -> i32 {
        if let Some(tid) = t
            && let TypeKind::Ref { sub, .. } = self.ast.types[tid].kind
        {
            t = Some(sub);
        }
        let Some(tid) = t else { return -1 };
        let is_slice = matches!(self.ast.types[tid].kind, TypeKind::Slice { .. });
        let is_arr = matches!(
            self.ast.types[tid].kind,
            TypeKind::Array { akind, .. } if akind != ArrayKind::Fixed
        );
        if !is_slice && !is_arr {
            return -1;
        }
        let arr_ty = if is_arr { Some(tid) } else { None };
        let path_vec = path.to_vec();
        let root_ty = self.ast.vardefs[root].ty;
        let root_is_ref =
            root_ty.is_some_and(|rt| matches!(self.ast.types[rt].kind, TypeKind::Ref { .. }));
        let rootcross = !path.is_empty() && path[0] == -1 && root_is_ref;
        let skip = if rootcross { 1 } else { 0 };
        let midcross = path[skip..].contains(&-1);
        let refcrossed = midcross || root_is_ref;
        let (ultkind, ultv) = if !refcrossed {
            (UltKind::Owned, Some(root))
        } else if midcross {
            (UltKind::Opaque, None)
        } else {
            self.ult_of(Some(root), is_slice)
        };
        self.intern_place(root, path_vec, tid, arr_ty, |p| {
            p.ref_crossed = refcrossed;
            p.reads_ref = reads_ref;
            p.ult_kind = ultkind;
            p.ult_v = ultv;
        })
    }

    pub fn intern_place(
        &mut self,
        root: VarDefId,
        path: Vec<i32>,
        t: TypeId,
        arr: Option<TypeId>,
        own: impl FnOnce(&mut Place),
    ) -> i32 {
        let key = (root, path.clone());
        if let Some(&id) = self.place_ids.get(&key) {
            return id;
        }
        let mut p = Place {
            root_v: Some(root),
            path,
            ult_v: None,
            ult_kind: UltKind::Opaque,
            ref_crossed: false,
            reads_ref: false,
            len_mut: false,
            slice: false,
            in_elem: false,
            cap: -1,
            arr,
        };
        own(&mut p);
        let (is_arr, akind, sz) = match &self.ast.types[t].kind {
            TypeKind::Array { akind, size, .. } => (true, Some(*akind), *size),
            _ => (false, None, -1),
        };
        p.len_mut = is_arr && akind != Some(ArrayKind::Var);
        if is_arr && akind == Some(ArrayKind::Limited) && sz >= 0 {
            p.cap = sz;
        }
        p.slice = !is_arr;
        p.in_elem =
            !is_arr || (akind != Some(ArrayKind::Grow) && akind != Some(ArrayKind::GrowShrink));
        let id = self.places.len() as i32;
        self.places.push(p);
        self.place_ids.insert(key, id);
        id
    }

    pub fn place_of(
        &mut self,
        n: NodeId,
        mut fail_idx: Option<&mut bool>,
        mut crossed: Option<&mut bool>,
        as_ty: Option<TypeId>,
    ) -> i32 {
        let mut path = Vec::new();
        let root;
        let mut reads_ref = false;
        let mut cur = n;
        loop {
            if let Some(t) = self.inlined_value(cur) {
                cur = t;
                continue;
            }
            if let NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } = self.ast.nodes[cur].kind
            {
                cur = expr;
                continue;
            }
            if let NodeKind::Ident { .. } = self.ast.nodes[cur].kind {
                root = self.ast.nodes[cur].vdef;
                break;
            }
            if let NodeKind::Dot { obj, .. } = self.ast.nodes[cur].kind {
                let field_idx = self.ast.nodes[cur].field_idx;
                if field_idx >= 0 {
                    let is_cur_n = cur == n;
                    let reads_stored = if let Some(aty) = as_ty.filter(|_| is_cur_n) {
                        self.ast.types[aty].is_ref_or_slice()
                    } else {
                        Self::reads_stored_ref(self.ast, cur)
                    };
                    if reads_stored {
                        path.push(-1);
                        if let Some(c) = crossed.as_deref_mut() {
                            *c = true;
                        }
                        let ft = if is_cur_n {
                            as_ty.or_else(|| Self::field_type_of(self.ast, cur))
                        } else {
                            None
                        };
                        if !ft.is_some_and(|fid| {
                            matches!(self.ast.types[fid].kind, TypeKind::Slice { .. })
                        }) {
                            reads_ref = true;
                        }
                    }
                    path.push(field_idx);
                    if self.ast.nodes[obj]
                        .expr_type
                        .is_some_and(|ot| matches!(self.ast.types[ot].kind, TypeKind::Ref { .. }))
                    {
                        path.push(-1);
                    }
                    cur = obj;
                    continue;
                }
            }
            if let NodeKind::Index { .. } = self.ast.nodes[cur].kind {
                if let Some(f) = fail_idx.as_deref_mut() {
                    *f = true;
                }
                if crossed.is_some() && Self::reads_stored_ref(self.ast, cur) {
                    *crossed.as_deref_mut().unwrap() = true;
                }
            }
            return -1;
        }
        let Some(r) = root else { return -1 };
        path.reverse();
        let ty = as_ty.or(self.ast.nodes[n].expr_type);
        self.place_for(r, &path, ty, reads_ref)
    }

    pub fn place_of_var(&mut self, v: Option<VarDefId>) -> i32 {
        let Some(mut cur_v) = v else { return -1 };
        let t = self.ast.vardefs[cur_v].ty;
        let mut path = Vec::new();
        while let Some(owner) = self.ast.vardefs[cur_v].component_owner {
            path.push(self.ast.vardefs[cur_v].component_field);
            cur_v = owner;
        }
        path.reverse();
        self.place_for(cur_v, &path, t, false)
    }

    pub fn elem_place_of(&mut self, n: NodeId) -> i32 {
        let (obj, tid) = match (&self.ast.nodes[n].kind, self.ast.nodes[n].expr_type) {
            (NodeKind::Index { obj, .. }, Some(t)) => (*obj, t),
            _ => return -1,
        };
        let is_slice = matches!(self.ast.types[tid].kind, TypeKind::Slice { .. });
        let is_var_arr = match &self.ast.types[tid].kind {
            TypeKind::Array { akind, .. } => *akind != ArrayKind::Fixed,
            _ => false,
        };
        if !is_slice && !is_var_arr {
            return -1;
        }
        let mut at = self.ast.nodes[obj].expr_type;
        if let Some(atid) = at
            && let TypeKind::Ref { sub, .. } = self.ast.types[atid].kind
        {
            at = Some(sub);
        }
        let Some(atid) = at else { return -1 };
        if !matches!(
            self.ast.types[atid].kind,
            TypeKind::Array { akind, .. } if akind != ArrayKind::Fixed
        ) {
            return -1;
        }
        let apid = self.place_of(obj, None, None, None);
        if apid < 0 {
            return -1;
        }
        let root = self.places[apid as usize].root_v.unwrap();
        let mut path = self.places[apid as usize].path.clone();
        path.push(-2);
        let ultkind = self.places[apid as usize].ult_kind;
        let ultv = self.places[apid as usize].ult_v;
        let readsref = self.places[apid as usize].reads_ref;
        let arr = if is_var_arr { Some(tid) } else { None };
        self.intern_place(root, path, tid, arr, |p| {
            p.ult_kind = ultkind;
            p.ult_v = ultv;
            p.ref_crossed = true;
            p.reads_ref = readsref;
        })
    }

    pub fn fresh_len_of(&mut self, init: NodeId) -> Term {
        match &self.ast.nodes[init].kind {
            NodeKind::ArrayLit {
                cap_expr,
                fill_val,
                fill_count,
                elems,
            } => {
                if cap_expr.is_some() {
                    return Term {
                        ok: true,
                        b: Self::zero(),
                        off: 0,
                    };
                }
                if fill_val.is_some() {
                    return self.term_of(*fill_count);
                }
                Term {
                    ok: true,
                    b: Self::zero(),
                    off: elems.len() as i64,
                }
            }
            NodeKind::StrLit { val, .. } => Term {
                ok: true,
                b: Self::zero(),
                off: val.len() as i64,
            },
            _ => Term::default(),
        }
    }

    pub fn global_cand(&self, v: VarDefId) -> bool {
        self.gge0.get(&v).copied().unwrap_or(false)
    }

    pub fn ge0(&self, v: VarDefId) -> bool {
        self.ge0.contains(&v) || (self.seed_globals && self.global_cand(v))
    }

    pub fn cand_of(&mut self, v: VarDefId) -> Option<&mut Cand> {
        if self.cands.contains_key(&v) {
            return self.cands.get_mut(&v);
        }
        if !self.seed_globals || !self.global_cand(v) {
            return None;
        }
        let c = self.cands.entry(v).or_default();
        c.decl_seen = true;
        Some(c)
    }

    pub fn reach(&self, v: Option<VarDefId>) -> bool {
        let Some(vid) = v else { return false };
        let vd = &self.ast.vardefs[vid];
        vd.is_global || vd.captured || self.addrof.contains(&vid)
    }

    pub fn index_places(&mut self) {
        self.ix_pid.clear();
        self.tmp_len.clear();
        let arrays: Vec<VarDefId> = self.index_arrays.iter().copied().collect();
        for a in arrays {
            // A borrowed pool's identity is the array its region lends.
            let pid = match self.pool_storage.get(&a).copied() {
                Some(storage) => self.place_of(storage, None, None, None),
                None => self.place_of_var(Some(a)),
            };
            self.ix_pid.insert(a, pid);
        }
    }

    /// The storage each borrowed pool's global identity is bound to: the
    /// local `with` region entry binds (`let __iK_p__b = storage;`, effects
    /// §3.7). A pool bound to more than one storage maps to none.
    pub fn find_pool_storage(&mut self) {
        if self.ast.surface.borrowed_pools.is_empty() {
            return;
        }
        type Key = (VarDefId, Vec<i32>);
        let mut found: std::collections::BTreeMap<VarDefId, Option<(NodeId, Key)>> =
            std::collections::BTreeMap::new();
        for n in 0..self.ast.nodes.len() {
            let NodeKind::VarDecl { names, inits, .. } = &self.ast.nodes[n].kind else {
                continue;
            };
            let (Some(local), Some(&init)) = (names.first(), inits.first()) else {
                continue;
            };
            let Some(global) = self.ast.surface.borrowed_pools.get(local) else {
                continue;
            };
            let Some(gd) = self
                .ast
                .lookup_global(global, "")
                .and_then(|g| self.ast.nodes[g].defs.first().copied())
            else {
                continue;
            };
            // The region binds a reference to the storage (`&storage`).
            let init = match self.ast.nodes[init].kind {
                NodeKind::Unary {
                    op: crate::token::TType::BitAnd,
                    expr,
                } => expr,
                _ => init,
            };
            let Some(key) = self.storage_key(init) else {
                continue;
            };
            let e = found.entry(gd).or_insert(Some((init, key.clone())));
            if e.as_ref().is_some_and(|(_, k)| *k != key) {
                *e = None;
            }
        }
        self.pool_storage = found
            .into_iter()
            .filter_map(|(g, s)| s.map(|(n, _)| (g, n)))
            .collect();
    }

    /// A storage expression `v.f.g` as its variable and field path.
    fn storage_key(&self, mut n: NodeId) -> Option<(VarDefId, Vec<i32>)> {
        let mut path = Vec::new();
        loop {
            match self.ast.nodes[n].kind {
                NodeKind::Ident { .. } => {
                    path.reverse();
                    return self.ast.nodes[n].vdef.map(|v| (v, path));
                }
                NodeKind::Dot { obj, .. } if self.ast.nodes[n].field_idx >= 0 => {
                    path.push(self.ast.nodes[n].field_idx);
                    n = obj;
                }
                _ => return None,
            }
        }
    }

    pub fn index_bound_of(&self, b: &Base) -> (i32, i32) {
        if b.kind == BaseKind::Tmp {
            return self.tmp_len.get(&b.id).copied().unwrap_or((-1, 0));
        }
        (|| {
            (b.kind == BaseKind::Var).then_some(())?;
            let vid = self.var_of[b.id as usize];
            let t = &self.ast.types[self.ast.vardefs[vid].ty?];
            let ix = t.ix.as_ref()?;
            let pid = ix
                .arr
                .and_then(|a| self.ix_pid.get(&a).copied())
                .unwrap_or(-1);
            Some((pid, cond(ix.upto, 0, -1)))
        })()
        .unwrap_or((-1, 0))
    }

    pub fn index_type_term(&mut self, t: Option<TypeId>) -> Term {
        (|| {
            (self.mode != Mode::Kills).then_some(())?;
            let te = &self.ast.types[t?];
            te.is_index_t().then_some(())?;
            let ix = te.ix.as_ref()?;
            let arr = ix.arr?;
            let pid = self.ix_pid.get(&arr).copied().filter(|&p| p >= 0)?;
            let TypeKind::PrimInt(storage) = te.kind else {
                return None;
            };
            let upto = ix.upto;
            let m = self.tmp_base();
            let hi = cond(
                storage == IntStorage::U64,
                Self::LEN_MAX,
                int_range(storage).1.min(Self::LEN_MAX),
            );
            self.tmp_ival.insert(m.id, (0, hi));
            self.tmp_len.insert(m.id, (pid, cond(upto, 0, -1)));
            Some(ok_term(m, 0))
        })()
        .unwrap_or_default()
    }

    #[inline]
    pub(crate) fn bin_args(&self, b: NodeId) -> Option<(NodeId, NodeId, crate::token::TType)> {
        match self.ast.nodes[b].kind {
            NodeKind::Binary { lhs, rhs, op } => Some((lhs, rhs, op)),
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn prim_int(&self, t: TypeId) -> Option<crate::token::IntStorage> {
        match self.ast.types[t].kind {
            TypeKind::PrimInt(s) => Some(s),
            _ => None,
        }
    }
}

#[inline]
pub(crate) fn cond<T>(c: bool, t: T, f: T) -> T {
    if c { t } else { f }
}

#[inline]
pub(crate) fn ok_term(b: Base, off: i64) -> Term {
    Term { ok: true, b, off }
}

#[inline]
pub(crate) fn ok_ival(lo: i64, hi: i64) -> Ival {
    Ival { ok: true, lo, hi }
}

#[inline]
pub(crate) fn sadd(a: i64, b: i64) -> i64 {
    Bce::sat_add(a, b)
}

#[inline]
pub(crate) fn ssub(a: i64, b: i64) -> i64 {
    Bce::sat_sub(a, b)
}

#[inline]
pub(crate) fn m_in(a: i64, b: i64) -> Option<i64> {
    Bce::mul_in(a, b)
}

#[inline]
pub(crate) fn z() -> Base {
    Bce::zero()
}

#[inline]
pub(crate) fn cap_range(lo: i64, hi: i64) -> bool {
    hi != Bce::INF && lo != Bce::INF && hi <= Bce::CCAP && lo >= -Bce::CCAP && lo <= hi
}

#[inline]
pub(crate) fn valid_quot_s(s: crate::token::IntStorage) -> bool {
    s != crate::token::IntStorage::U64
        && s != crate::token::IntStorage::Varint
        && crate::ast::int_bits(s) <= 64
}

#[inline]
pub(crate) fn push_uniq(nodes: &mut Vec<Base>, b: Base) {
    if !nodes.contains(&b) {
        nodes.push(b);
    }
}

#[inline]
pub(crate) fn edge_bounds(edges: &mut Vec<(usize, usize, i64)>, i: usize, lo: i64, hi: i64) {
    edges.extend([(0, i, lo), (i, 0, hi)]);
}
