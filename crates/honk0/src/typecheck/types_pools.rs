use crate::ast::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

fn beyond(tc: &mut TypeCheck, v: VarDefId, t: TypeId, rd: i32, of: TypeId, out: &mut Roots) {
    if !tc.ast.vardefs[v].is_param
        || !tc.ast.vardefs[v].ref_root_known
        || !tc.reaches_through_refs(t, of)
    {
        return;
    }
    let alts = tc.ast.vardefs[v].ref_prov.roots.alts.clone();
    for a in alts {
        let d = a.root.map_or(0, |r| tc.ast.vardefs[r].depth);
        if d <= rd {
            out.add_alt(RootAlt {
                root: a.root,
                exact: false,
                ..Default::default()
            });
        }
    }
}

fn consider_var(
    tc: &mut TypeCheck,
    v: VarDefId,
    rd: i32,
    of: TypeId,
    slots: bool,
    out: &mut Roots,
) {
    let Some(v_ty) = tc.ast.vardefs[v].ty else {
        return;
    };
    if crate::ast::types::is_ref_or_slice(&tc.ast.types[v_ty]) {
        if !tc.ast.vardefs[v].ref_root_known {
            return;
        }
        if slots
            && tc.slice_var_of(Some(v)).is_some()
            && (tc.ast.vardefs[v].slot_ref || tc.ast.vardefs[v].is_global)
            && tc.ast.vardefs[v].depth <= rd
            && tc.can_contain(v_ty, of)
        {
            out.add_alt(RootAlt {
                root: Some(v),
                exact: true,
                ..Default::default()
            });
        }
        let pt = tc.pointee_of(v_ty);
        if tc.can_contain(pt, of) {
            let alts = tc.ast.vardefs[v].ref_prov.roots.alts.clone();
            for a in alts {
                let d = a.root.map_or(0, |r| tc.ast.vardefs[r].depth);
                if d <= rd {
                    out.add_alt(RootAlt {
                        root: a.root,
                        exact: a.exact,
                        from: a.from,
                        ..Default::default()
                    });
                }
            }
        }
        beyond(tc, v, pt, rd, of, out);
    } else {
        if tc.ast.vardefs[v].depth <= rd && tc.can_contain(v_ty, of) {
            out.add_alt(RootAlt {
                root: Some(v),
                exact: true,
                ..Default::default()
            });
        }
        beyond(tc, v, v_ty, rd, of, out);
    }
}

/// What a relative reference's pool and an index type's array name (§3.9,
/// §3.11).
const POOL_MEMBER: &str = "a pool must be a pool member of a capability instance (§3.9, §3.11)";

impl<'a> TypeCheck<'a> {
    pub fn named_array_component(&mut self, global: VarDefId, name: &str, line: Line) -> VarDefId {
        let Some(dot) = name.find('.') else {
            return global;
        };
        let field = &name[dot + 1..];
        if field.contains('.') {
            self.error_line(
                line,
                format!("in {name}: {POOL_MEMBER}, and {name} is not a member of one"),
            );
        }
        let key = (global, field.to_string());
        if let Some(&c) = self.namedcomponents.get(&key) {
            return c;
        }
        let g_name = self.ast.vardefs[global].name.clone();
        let is_var = self.ast.vardefs[global].is_var;
        let c = self.ast.new_var_def(format!("{g_name}.{field}"), line);
        self.ast.vardefs[c].is_global = true;
        self.ast.vardefs[c].is_var = is_var;
        self.ast.vardefs[c].component_owner = Some(global);
        self.namedcomponents.insert(key, c);
        c
    }

    pub fn validate_named_components(&mut self) {
        let components: Vec<((VarDefId, String), VarDefId)> = self
            .namedcomponents
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        for ((owner, field), c) in components {
            let c_line = self.ast.vardefs[c].line;
            let c_name = self.ast.vardefs[c].name.clone();
            let t_opt = self.ast.vardefs[owner].ty;
            let Some(t) = t_opt else {
                self.error_line(
                    c_line,
                    format!("in {c_name}: {POOL_MEMBER}, and {c_name} is not a member of one"),
                );
            };
            let (st, t_cq) = match &self.ast.types[t].kind {
                TypeKind::Struct { st, .. } if self.ast.structs[*st].is_root => {
                    (*st, self.ast.types[t].cq)
                }
                _ => {
                    self.error_line(
                        c_line,
                        format!("in {c_name}: {POOL_MEMBER}, and {c_name} is not a member of one"),
                    );
                }
            };
            let comp_field = self.ast.vardefs[c].component_field;
            if comp_field < 0 {
                let st_name = self.ast.structs[st].name.clone();
                self.error_line(
                    c_line,
                    format!("in {c_name}: {POOL_MEMBER}, and {st_name} has no member {field}"),
                );
            }
            let f_const = self.ast.structs[st].fields[comp_field as usize].is_const;
            let c_ty_cq = self.ast.vardefs[c]
                .ty
                .is_some_and(|ct| self.ast.types[ct].cq);
            if t_cq || f_const || c_ty_cq {
                self.error_line(
                    c_line,
                    format!("in {c_name}: a named array component must be mutable"),
                );
            }
        }
    }

    /// `__iK_m` names instance K's member `m`; one returning a resizable
    /// array that is not grow-only is no pool (§3.9, §5.2).
    fn instance_member_not_pool(&mut self, pool_name: &str, line: crate::diag::Line) {
        let Some((k, m)) = pool_name
            .strip_prefix("__i")
            .and_then(|r| r.split_once('_'))
            .filter(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
        else {
            return;
        };
        let suffix = format!("__i{k}");
        let sub = self.ast.effects.iter().find_map(|e| {
            if !e.name.ends_with(&suffix) {
                return None;
            }
            let d = e.members.iter().find(|d| d.name == m && !d.is_effect)?;
            let &rt = d.rets.first()?;
            match self.ast.types[rt].kind {
                TypeKind::Ref { sub, .. } => Some(sub),
                _ => None,
            }
        });
        let Some(sub) = sub else {
            return;
        };
        if !matches!(self.ast.types[sub].kind, TypeKind::Array { akind, .. } if akind != ArrayKind::Grow)
        {
            return;
        }
        let ts = self.type_str(sub);
        let msg = self.declared_generically(format!(
            "in {pool_name}: a relative reference's pool must be a grow-only resizable pool member ({pool_name}: T[>..]), not {ts} (§3.9)"
        ));
        self.error_line(line, msg);
    }

    pub fn resolve_pools(&mut self) {
        let n_types = self.ast.types.len();
        for tid in 0..n_types {
            let (pool_name, pool_ns, sub, len_storage, line) = match &self.ast.types[tid].kind {
                TypeKind::Ref {
                    pool_name,
                    pool_ns,
                    sub,
                    len_storage,
                    ..
                } if !pool_name.is_empty() => (
                    pool_name.clone(),
                    pool_ns.clone(),
                    *sub,
                    *len_storage,
                    self.ast.types[tid].line,
                ),
                _ => continue,
            };
            let line = self.ast.surface.pool_at.get(&tid).copied().unwrap_or(line);
            let base_name = pool_name.split('.').next().unwrap_or(&pool_name);
            let g = self.ast.lookup_global(base_name, &pool_ns);
            let g_def = g.and_then(|gid| self.ast.nodes[gid].defs.first().copied());
            let Some(first_def) = g_def else {
                self.check_pool_member_result(&pool_name, &pool_ns, line, false);
                self.instance_member_not_pool(&pool_name, line);
                let ts = self.type_str(sub);
                let ls_name = len_storage.map_or("".to_string(), |s| s.name().to_string());
                self.error_line(
                    line,
                    format!(
                        "in {pool_name}: a relative reference's pool must be a pool member of a capability, and no {pool_name} is in scope at this declaration; use the self-relative form {ts}&<{ls_name}> instead (§3.9)"
                    ),
                );
            };
            let pool_vd = self.named_array_component(first_def, &pool_name, line);
            if let TypeKind::Ref { pool, .. } = &mut self.ast.types[tid].kind {
                *pool = Some(pool_vd);
            }
            self.poolglobals.insert(pool_vd);
            if let Some(owner) = self.ast.vardefs[pool_vd].component_owner {
                self.poolowners.insert(owner);
            }
        }
    }

    pub fn resolve_index_types(&mut self) {
        let n_types = self.ast.types.len();
        for tid in 0..n_types {
            let (name, ns, line) = match &self.ast.types[tid].kind {
                TypeKind::PrimInt(_) => {
                    if let Some(ix) = &self.ast.types[tid].ix {
                        if ix.arr.is_none() {
                            (ix.name.clone(), ix.ns.clone(), ix.at)
                        } else {
                            continue;
                        }
                    } else {
                        continue;
                    }
                }
                _ => continue,
            };
            let base_name = name.split('.').next().unwrap_or(&name);
            let g = self.ast.lookup_global(base_name, &ns);
            let g_def = g.and_then(|gid| self.ast.nodes[gid].defs.first().copied());
            let Some(first_def) = g_def else {
                self.check_pool_member_result(&name, &ns, line, true);
                self.error_line(
                    line,
                    format!(
                        "the array of an index type must be a pool member of a capability, and {name} is a local array: a local or parameter has no name where a type is declared (§3.11)"
                    ),
                );
            };
            let arr_vd = self.named_array_component(first_def, &name, line);
            if let Some(ix) = &mut self.ast.types[tid].ix {
                ix.arr = Some(arr_vd);
            }
        }
    }

    pub fn validate_index_type(&mut self, t: TypeId) {
        let Some(ix) = &self.ast.types[t].ix else {
            return;
        };
        let name_at = ix.at;
        let Some(a) = ix.arr else { return };
        let at_opt = self.ast.vardefs[a].ty;
        let is_grow = at_opt.is_some_and(|at| {
            matches!(
                self.ast.types[at].kind,
                TypeKind::Array {
                    akind: ArrayKind::Grow,
                    ..
                }
            )
        });
        let is_var = self.ast.vardefs[a].is_var;
        let a_name = self.ast.vardefs[a].name.clone();
        let full_name = self.ast.types[t]
            .ix
            .as_ref()
            .map_or(a_name.clone(), |ix| ix.name.clone());
        if is_grow && !is_var {
            self.error_line(
                name_at,
                format!("the array of an index type must be a pool member of a capability, and {full_name} is a let constant"),
            );
        }
        if at_opt.is_some_and(|at| {
            matches!(
                self.ast.types[at].kind,
                TypeKind::Array {
                    akind: ArrayKind::Fixed,
                    ..
                }
            )
        }) {
            let ts = self.type_str(at_opt.unwrap());
            self.error_line(
                name_at,
                format!("the array of an index type must be a pool member of a capability instance returning a grow-only array (T[>..]&), and {full_name} returns {ts}&"),
            );
        }
        if !is_grow || !is_var {
            let ts =
                at_opt.map_or_else(|| "an unresolved type".to_string(), |at| self.type_str(at));
            // A member's return type, as its capability declares it.
            // (An instance's storage is the global `__iK_<member>`.)
            let member = full_name
                .strip_prefix("__i")
                .and_then(|r| r.split_once('_'))
                .map(|(_, m)| m)
                .or_else(|| full_name.split_once('.').map(|(_, m)| m));
            let ret = member.map(|member| {
                self.ast
                    .effects
                    .iter()
                    .flat_map(|e| e.members.iter())
                    .find(|d| d.name == member)
                    .and_then(|d| d.rets.first().copied())
            });
            if let Some(Some(r)) = ret {
                let mut shown = String::new();
                crate::dump::dump_type(self.ast, r, &mut shown, usize::MAX);
                self.error_line(
                    name_at,
                    format!("the array of an index type must be a pool member of a capability instance returning a grow-only array (T[>..]&), and {full_name} returns {shown} (§3.11)"),
                );
            }
            self.error_line(
                name_at,
                format!(
                    "the array of an index type must be a grow-only resizable pool member ({a_name}: T[>..]), not {ts}, since the type relies on its length never going down (§3.11)"
                ),
            );
        }
        let at = at_opt.unwrap();
        let sub = match self.ast.types[at].kind {
            TypeKind::Array { sub, .. } => sub,
            _ => unreachable!(),
        };
        if self.class_of(sub) != SizeClass::Fixed {
            let ts = self.type_str(at);
            self.error_line(
                name_at,
                format!(
                    "in {a_name}: {ts} holds variable-size elements, which cannot be indexed, so nothing can be an index of it (§3.11)"
                ),
            );
        }
    }

    /// Whether `root` is the array pool `pool`'s handler borrows (effects
    /// §3.7: the pool may be "a parameter the handler owns or borrows"):
    /// the region's reference to it (`__iK_p__b`) is rooted exactly there.
    pub fn borrowed_pool_at(&self, pool: VarDefId, root: Option<VarDefId>) -> bool {
        let Some(root) = root else { return false };
        let gname = &self.ast.vardefs[pool].name;
        let Some(local) = (self.ast.surface.borrowed_pools.iter())
            .find(|(_, g)| *g == gname)
            .map(|(l, _)| l)
        else {
            return false;
        };
        self.vars.iter().any(|&vd| {
            let v = &self.ast.vardefs[vd];
            v.name == *local
                && v.ref_prov.roots.exact()
                && v.ref_prov.roots.root(&self.ast.vardefs) == Some(root)
        })
    }

    /// Pool names proved to denote this exact physical root. Sorting makes
    /// the facts a stable specialization key; alternatives never add facts.
    pub fn pools_of(&mut self, r: Option<VarDefId>) -> Vec<VarDefId> {
        let Some(r) = r else { return Vec::new() };
        let mut pools = self.ast.vardefs[r].class_pools.clone();
        if self.ast.vardefs[r].is_global
            && (self.poolglobals.contains(&r) || self.poolowners.contains(&r))
        {
            pools.push(r);
        }
        if let Some(co) = self.ast.vardefs[r].component_owner {
            for owner in self.pools_of(Some(co)) {
                let o_ty = self.ast.vardefs[owner].ty;
                let c_base = self.ast.vardefs[r].component_base;
                if let (Some(ot), Some(cb)) = (o_ty, c_base)
                    && self.type_eq(ot, cb)
                {
                    let cf = self.ast.vardefs[r].component_field;
                    if cf >= 0 && (cf as usize) < self.ast.vardefs[owner].components.len() {
                        let c = self.ast.vardefs[owner].components[cf as usize];
                        if self.poolglobals.contains(&c) {
                            pools.push(c);
                        }
                    }
                }
            }
        }
        for &pool in &self.poolglobals {
            if self.borrowed_pool_at(pool, Some(r)) {
                pools.push(pool);
            }
        }
        pools.sort_unstable();
        pools.dedup();
        pools
    }

    /// Both sets contain only identities proved for one root, so a shared
    /// identity proves equality; a union of possible roots would not.
    pub fn same_pool_root(&mut self, a: Option<VarDefId>, b: Option<VarDefId>) -> bool {
        let a = self.pools_of(a);
        let b = self.pools_of(b);
        a.iter().any(|p| b.contains(p))
    }

    pub fn validate_pool(&mut self, t: TypeId) {
        let line = self
            .ast
            .surface
            .pool_at
            .get(&t)
            .copied()
            .unwrap_or(self.ast.types[t].line);
        let (pool_vd, sub) = match &self.ast.types[t].kind {
            TypeKind::Ref { pool, sub, .. } => (pool.unwrap(), *sub),
            _ => return,
        };
        let pt_opt = self.ast.vardefs[pool_vd].ty;
        let is_grow = pt_opt.is_some_and(|pt| {
            matches!(
                self.ast.types[pt].kind,
                TypeKind::Array {
                    akind: ArrayKind::Grow,
                    ..
                }
            )
        });
        let pname = self.ast.vardefs[pool_vd].name.clone();
        if !is_grow {
            let ts =
                pt_opt.map_or_else(|| "an unresolved type".to_string(), |pt| self.type_str(pt));
            self.error_line(
                line,
                if pt_opt.is_some_and(|pt| matches!(self.ast.types[pt].kind, TypeKind::Array { .. })) {
                    self.declared_generically(format!(
                        "in {pname}: a relative reference's pool must be a grow-only resizable pool member ({pname}: T[>..]), not {ts} (§3.9)"
                    ))
                } else {
                    format!(
                        "in {pname}: a relative reference's pool must be a pool member returning a grow-only array, and {pname} returns {ts}& (§3.9)"
                    )
                },
            );
        }
        if !self.ast.vardefs[pool_vd].is_var {
            self.error_line(
                line,
                format!("in {pname}: a relative reference's pool must be a pool member of a capability instance, and {pname} is not a var (§3.9)"),
            );
        }
        let pt = pt_opt.unwrap();
        if !self.can_contain(pt, sub) {
            let pts = self.type_str(pt);
            let subs = self.type_str(sub);
            self.error_line(
                line,
                self.declared_generically(format!("in {pname}: {pts} cannot hold a value of type {subs}, so nothing in it can be pointed at (§3.9)")),
            );
        }
    }

    pub fn can_contain(&mut self, t: TypeId, of: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Struct { .. }
            | TypeKind::Enum { .. }
            | TypeKind::Variant { .. }
            | TypeKind::Array { .. } => {
                let key = (t, of);
                if let Some(&ans) = self.cancontain.get(&key) {
                    return ans;
                }
                if self.typesbuilding > 0
                    || !self.stabletypes.ready(self.ast, Some(t))
                    || !self.stabletypes.ready(self.ast, Some(of))
                {
                    return self.can_contain_walk(t, of);
                }
                let res = self.can_contain_walk(t, of);
                self.cancontain.insert(key, res);
                res
            }
            _ => self.can_contain_walk(t, of),
        }
    }

    pub fn can_contain_walk(&mut self, t: TypeId, of: TypeId) -> bool {
        if self.type_eq(t, of) {
            return true;
        }
        if self.loaded_type_eq(t, of) {
            return true;
        }
        if let TypeKind::Struct { st, .. } = self.ast.types[t].kind
            && self.ast.structs[st].is_root
        {
            return false;
        }
        if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            return self.can_contain(sub, of);
        }
        self.any_field(t, |tc, ft| tc.can_contain(ft, of))
    }

    pub fn may_hold_value_of(&mut self, t: TypeId, of: TypeId) -> bool {
        if self.may_same_type(t, of) {
            return true;
        }
        if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            return self.may_hold_value_of(sub, of);
        }
        self.any_field(t, |tc, ft| tc.may_hold_value_of(ft, of))
    }

    pub fn may_same_type(&mut self, a: TypeId, b: TypeId) -> bool {
        let adt = |tc: &TypeCheck, x: TypeId| {
            matches!(
                tc.ast.types[x].kind,
                TypeKind::Enum { .. } | TypeKind::Variant { .. }
            )
        };
        let adt_a = adt(self, a);
        let adt_b = adt(self, b);
        if adt_a || adt_b {
            if !adt_a || !adt_b {
                return false;
            }
            if let (TypeKind::Enum { en: ea, .. }, TypeKind::Enum { en: eb, .. }) =
                (&self.ast.types[a].kind, &self.ast.types[b].kind)
            {
                return ea == eb;
            }
            return true;
        }
        if std::mem::discriminant(&self.ast.types[a].kind)
            != std::mem::discriminant(&self.ast.types[b].kind)
        {
            return false;
        }
        match (
            &self.ast.types[a].kind.clone(),
            &self.ast.types[b].kind.clone(),
        ) {
            (TypeKind::Struct { st: sa, .. }, TypeKind::Struct { st: sb, .. }) => sa == sb,
            (TypeKind::PrimInt(ia), TypeKind::PrimInt(ib)) => {
                ia == ib || *ia == IntStorage::Varint || *ib == IntStorage::Varint
            }
            (TypeKind::PrimFloat { is_f32: fa }, TypeKind::PrimFloat { is_f32: fb }) => fa == fb,
            (
                TypeKind::Array {
                    akind: ka, sub: sa, ..
                },
                TypeKind::Array {
                    akind: kb, sub: sb, ..
                },
            ) => ka == kb && self.may_same_type(*sa, *sb),
            _ => true,
        }
    }

    pub fn pointee_of(&mut self, t: TypeId) -> TypeId {
        match self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => self.load_type(sub),
            TypeKind::Slice { sub } => sub,
            _ => self.ast.void_type,
        }
    }

    pub fn lexical_vars<F: FnMut(&mut Self, VarDefId)>(
        &mut self,
        fi: usize,
        mut seen: Option<&mut Vec<bool>>,
        f: &mut F,
    ) {
        let mut cur = fi as isize;
        while cur >= 0 {
            let ucur = cur as usize;
            if let Some(s) = seen.as_deref_mut() {
                if ucur < s.len() && s[ucur] {
                    break;
                }
                if ucur < s.len() {
                    s[ucur] = true;
                }
            }
            let (varbase, isdefault, lexframe, limit) = {
                let fr = &self.frames[ucur];
                let limit = if ucur == self.frames.len() - 1 {
                    self.vars.len()
                } else {
                    self.frames[ucur + 1].varbase
                };
                (fr.varbase, fr.isdefault, fr.lexframe, limit)
            };
            let mut i = limit as isize - 1;
            while i >= varbase as isize {
                let vd = self.vars[i as usize];
                f(self, vd);
                i -= 1;
            }
            cur = if isdefault { cur - 1 } else { lexframe };
        }
    }

    pub fn visible_vars<F: FnMut(&mut Self, VarDefId)>(&mut self, mut f: F) {
        if self.frames.is_empty() {
            return;
        }
        let fi = self.frames.len() - 1;
        self.lexical_vars(fi, None, &mut f);
    }

    pub fn shrink_scan_vars<F: FnMut(&mut Self, VarDefId)>(&mut self, mut f: F) {
        let mut seen = vec![false; self.frames.len()];
        let mut fi = self.frames.len() as isize - 1;
        while fi >= 0 {
            self.lexical_vars(fi as usize, Some(&mut seen), &mut f);
            if !self.frames[fi as usize].isfunval {
                break;
            }
            fi -= 1;
        }
    }

    pub fn static_can_contain(&mut self, of: TypeId) -> bool {
        matches!(self.ast.types[of].kind, TypeKind::PrimInt(IntStorage::U8))
    }

    pub fn reached_through_refs(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        let mut work = Vec::new();
        self.ref_pointees(t, &mut work);
        while let Some(p) = work.pop() {
            let mut again = false;
            for &s in out.iter() {
                if self.type_eq(s, p) {
                    again = true;
                    break;
                }
            }
            if again {
                continue;
            }
            out.push(p);
            self.ref_pointees(p, &mut work);
        }
    }

    pub fn reaches_through_refs(&mut self, t: TypeId, of: TypeId) -> bool {
        let key = (t, of);
        if let Some(&ans) = self.reachesthrough.get(&key) {
            return ans;
        }
        let walk = |tc: &mut TypeCheck| -> bool {
            let mut reached = Vec::new();
            tc.reached_through_refs(t, &mut reached);
            for p in reached {
                if tc.can_contain(p, of) {
                    return true;
                }
            }
            false
        };
        if self.typesbuilding > 0
            || !self.stabletypes.ready(self.ast, Some(t))
            || !self.stabletypes.ready(self.ast, Some(of))
        {
            return walk(self);
        }
        let res = walk(self);
        self.reachesthrough.insert(key, res);
        res
    }

    pub fn bound_reach(&mut self, r: VarDefId, out: &mut Vec<TypeId>) {
        if let Some(ty) = self.ast.vardefs[r].ty {
            self.reached_through_refs(ty, out);
        } else {
            out.extend(self.ast.vardefs[r].class_reach.iter().copied());
        }
    }

    pub fn root_candidates(
        &mut self,
        of: TypeId,
        d: i32,
        globalsonly: bool,
        writable: bool,
        slots: bool,
    ) -> Roots {
        let mut out = Roots::default();
        let mut vis = Vec::new();
        if !globalsonly {
            self.visible_vars(|tc, v| {
                if !tc.ast.vardefs[v].is_global {
                    vis.push(v);
                }
            });
        }
        for v in vis {
            consider_var(self, v, d, of, slots, &mut out);
        }
        let mut unchecked = false;
        let globals = self.ast.globals.clone();
        for g in globals {
            let defs = self.ast.nodes[g].defs.clone();
            let g_is_ref_or_slice = match &self.ast.nodes[g].kind {
                NodeKind::VarDecl { ty: Some(t), .. } => {
                    crate::ast::types::is_ref_or_slice(&self.ast.types[*t])
                }
                _ => false,
            };
            for gd in defs {
                consider_var(self, gd, 0, of, slots, &mut out);
                let comps = self.ast.vardefs[gd].components.clone();
                for c in comps {
                    if c != usize::MAX {
                        consider_var(self, c, 0, of, slots, &mut out);
                    }
                }
                if self.ast.vardefs[gd].ty.is_none() && !g_is_ref_or_slice {
                    unchecked = true;
                }
            }
        }
        let mut hasstatic =
            out.alts.iter().any(|a| a.root.is_none()) || self.static_can_contain(of);
        out.alts.retain(|a| a.root.is_some());
        if writable && !out.none() {
            hasstatic = false;
        }
        if hasstatic {
            out.add_alt(RootAlt {
                root: None,
                exact: true,
                ..Default::default()
            });
        }
        if unchecked && self.cur_real_frame().spec.is_some() {
            out.add_alt(RootAlt {
                root: None,
                exact: false,
                ..Default::default()
            });
        }
        out
    }
}
