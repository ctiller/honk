use std::collections::HashSet;

use crate::ast::*;
use crate::diag::Line;

use super::state::*;

pub struct HolderSeenQuery<'a> {
    pub where_line: Option<&'a mut Line>,
    pub seen: &'a mut HashSet<VarDefId>,
    pub hit: Option<&'a mut usize>,
    pub via: Option<&'a mut Option<TypeId>>,
}

pub struct StoredSlotQuery<'a> {
    pub holder: VarDefId,
    pub pointee: Option<TypeId>,
    pub sliceref: bool,
    pub r: Option<VarDefId>,
    pub exact: bool,
    pub arr: VarDefId,
    pub arrtype: Option<TypeId>,
    pub where_line: Option<&'a mut Line>,
    pub seen: &'a mut HashSet<VarDefId>,
}

impl<'a> TypeCheck<'a> {
    pub fn holder_may_point_into(
        &mut self,
        (holder, arr): (VarDefId, VarDefId),
        arrtype: Option<TypeId>,
        from: usize,
        where_line: Option<&mut Line>,
        hit: Option<&mut usize>,
        via: Option<&mut Option<TypeId>>,
    ) -> bool {
        let mut seen = HashSet::new();
        let mut query = HolderSeenQuery {
            where_line,
            seen: &mut seen,
            hit,
            via,
        };
        self.holder_may_point_into_seen(holder, arr, arrtype, from, &mut query)
    }

    pub fn holder_may_point_into_seen(
        &mut self,
        holder: VarDefId,
        arr: VarDefId,
        arrtype: Option<TypeId>,
        from: usize,
        query: &mut HolderSeenQuery<'_>,
    ) -> bool {
        if !query.seen.insert(holder) {
            return false;
        }
        if let Some(hty) = self.ast.vardefs[holder].ty
            && self.class_of(hty) == SizeClass::Root
        {
            for c in self.ast.vardefs[holder].components.clone() {
                let mut start = from;
                let mut since = 0;
                let c_ty = self.ast.vardefs[c].ty;
                if !self.pathslive
                    && c_ty.is_some_and(|ct| {
                        let loaded = self.load_type(ct);
                        self.killed_for(c, Some(c), loaded, arrtype, &mut since)
                    })
                {
                    start = start.max(since);
                }
                let mut sub = HolderSeenQuery {
                    where_line: query.where_line.as_deref_mut(),
                    seen: query.seen,
                    hit: query.hit.as_deref_mut(),
                    via: query.via.as_deref_mut(),
                };
                if self.holder_may_point_into_seen(c, arr, arrtype, start, &mut sub) {
                    return true;
                }
            }
        }
        if !self.pathslive
            && let Some(hty) = self.ast.vardefs[holder].ty
            && !is_ref_or_slice(&self.ast.types[hty])
        {
            let loaded = self.load_type(hty);
            if !self.can_hold_view_into(loaded, arrtype) {
                return false;
            }
        }
        let Some(indices) = self.stores_by_container.get(&holder).cloned() else {
            return false;
        };
        let pos = indices.partition_point(|&idx| idx < from);
        let store_count = self.storeevents.len();
        for &i in &indices[pos..] {
            if i >= store_count || self.stored_later(i) || self.store_hidden(i) {
                continue;
            }
            let e = self.storeevents[i].clone();
            let mut is_hit = false;
            if let Some(src) = e.src {
                if self.ast.vardefs[src].is_global {
                    is_hit = self.depth(Some(arr)) == 0
                        && (e.pointee.is_none()
                            || arrtype.is_none()
                            || arrtype.is_some_and(|at| self.can_contain(at, e.pointee.unwrap())));
                    if is_hit && let Some(w) = query.where_line.as_deref_mut() {
                        *w = e.at;
                    }
                } else if self.ast.vardefs[src].ty.is_none()
                    && e.class_read
                    && src == arr
                    && self.excl_param_class(arr)
                {
                    // What a function reads out of its own `excl` storage
                    // links where the caller's stores into that storage did:
                    // its shrink is judged here (§5.1, §9.6).
                    let caller = self.ast.vardefs[src].class_from;
                    let mut sub = HolderSeenQuery {
                        where_line: None,
                        seen: query.seen,
                        hit: None,
                        via: None,
                    };
                    is_hit = caller.is_some_and(|r| {
                        self.holder_may_point_into_seen(r, r, arrtype, 0, &mut sub)
                    });
                    if is_hit && let Some(w) = query.where_line.as_deref_mut() {
                        *w = e.at;
                    }
                } else if self.ast.vardefs[src].ty.is_none() && e.class_read {
                    let mut sub = HolderSeenQuery {
                        where_line: query.where_line.as_deref_mut(),
                        seen: query.seen,
                        hit: None,
                        via: query.via.as_deref_mut(),
                    };
                    is_hit = self.holder_may_point_into_seen(src, arr, arrtype, 0, &mut sub);
                } else if self.ast.vardefs[src].ty.is_none() {
                    // Another parameter's storage is disjoint from the
                    // function's `excl` parameter's target (§9.6).
                    is_hit = !(src != arr && self.excl_param_class(arr))
                        && self.depth(Some(arr)) <= self.depth(Some(src))
                        && (e.pointee.is_none()
                            || arrtype.is_none()
                            || arrtype.is_some_and(|at| self.can_contain(at, e.pointee.unwrap())));
                    if is_hit && let Some(w) = query.where_line.as_deref_mut() {
                        *w = e.at;
                    }
                } else {
                    let mut sub = HolderSeenQuery {
                        where_line: query.where_line.as_deref_mut(),
                        seen: query.seen,
                        hit: None,
                        via: query.via.as_deref_mut(),
                    };
                    is_hit = self.holder_may_point_into_seen(src, arr, arrtype, 0, &mut sub);
                }
            } else if e.exact {
                is_hit = e.root == Some(arr);
            } else if let Some(root) = e.root {
                is_hit = !(root != arr
                    && self.ast.vardefs[root].ty.is_none()
                    && self.excl_param_class(arr))
                    && self.depth(Some(arr)) <= self.depth(Some(root))
                    && (e.pointee.is_none()
                        || arrtype.is_none()
                        || arrtype.is_some_and(|at| self.can_contain(at, e.pointee.unwrap())));
            }

            if is_hit {
                if (e.src.is_none() || self.ast.vardefs[e.src.unwrap()].is_global)
                    && let Some(w) = query.where_line.as_deref_mut()
                {
                    *w = e.at;
                }
                if let Some(h) = query.hit.as_deref_mut() {
                    *h = i;
                }
                return true;
            }
        }

        for &i in &indices[pos..] {
            if i >= store_count || self.stored_later(i) || self.store_hidden(i) {
                continue;
            }
            let e = self.storeevents[i].clone();
            if let Some(src) = e.src
                && (self.ast.vardefs[src].ty.is_some() || self.ast.vardefs[src].is_global)
            {
                continue;
            }
            let (target_r, target_exact) = if let Some(src) = e.src {
                (Some(src), e.class_read)
            } else {
                (e.root, e.exact)
            };
            let through = self.stored_slot_may_point_into(StoredSlotQuery {
                holder,
                pointee: e.pointee,
                sliceref: e.slice_ref,
                r: target_r,
                exact: target_exact,
                arr,
                arrtype,
                where_line: query.where_line.as_deref_mut(),
                seen: query.seen,
            });
            if let Some(th) = through {
                if let Some(w) = query.where_line.as_deref_mut() {
                    *w = e.at;
                }
                if let Some(h) = query.hit.as_deref_mut() {
                    *h = i;
                }
                if let Some(v) = query.via.as_deref_mut() {
                    *v = Some(th);
                }
                return true;
            }
        }
        false
    }

    pub fn stored_slot_may_point_into(&mut self, query: StoredSlotQuery<'_>) -> Option<TypeId> {
        let r_id = query.r?;
        if self.ast.vardefs[r_id].is_global {
            return None;
        }
        let mut slots = Vec::new();
        if let Some(pt) = query.pointee {
            slots.push((pt, query.sliceref));
        } else if let Some(hty) = self.ast.vardefs[query.holder].ty {
            self.ref_slots(hty, &mut slots);
        }
        let r_byteview = self.ast.vardefs[r_id].content_byte_view
            || (self.ast.vardefs[r_id].ty.is_some_and(|rt| {
                is_ref_or_slice(&self.ast.types[rt]) && self.ast.vardefs[r_id].ref_prov.byte_view
            }));

        let mut via: Option<TypeId> = None;
        let mut slicevia: Option<TypeId> = None;
        let mut contentsvia: Option<TypeId> = None;

        for (st, slice) in slots {
            let kind_set = if slice {
                slicevia.is_some()
            } else {
                contentsvia.is_some()
            };
            if kind_set || !self.slot_reaches(st, query.arrtype, r_byteview) {
                continue;
            }
            if slice {
                slicevia = Some(st);
            } else {
                contentsvia = Some(st);
            }
            if via.is_none() {
                via = Some(st);
            }
        }

        let via = via?;
        if query.exact
            && self.ast.vardefs[r_id]
                .ty
                .is_some_and(|rt| !is_ref_or_slice(&self.ast.types[rt]))
        {
            let mut sub = HolderSeenQuery {
                where_line: query.where_line,
                seen: query.seen,
                hit: None,
                via: None,
            };
            return if self.holder_may_point_into_seen(r_id, query.arr, query.arrtype, 0, &mut sub) {
                Some(via)
            } else {
                None
            };
        }

        if query.exact && self.is_class_root(Some(r_id)) {
            let dep_arr = self.depth(Some(query.arr));
            let dep_r = self.depth(Some(r_id));
            if slicevia.is_some() && dep_arr <= dep_r {
                return slicevia;
            }
            let mut sub = HolderSeenQuery {
                where_line: query.where_line,
                seen: query.seen,
                hit: None,
                via: None,
            };
            if contentsvia.is_some()
                && self.holder_may_point_into_seen(r_id, query.arr, query.arrtype, 0, &mut sub)
            {
                return contentsvia;
            }
            return None;
        }

        // A slice or reference slot leads to what its record binds it to.
        if query.exact
            && self.ast.vardefs[r_id].ref_root_known
            && self.ast.vardefs[r_id]
                .ty
                .is_some_and(|rt| is_ref_or_slice(&self.ast.types[rt]))
        {
            return self
                .ref_may_point_into(r_id, query.arr, true, None)
                .then_some(via);
        }
        if self.depth(Some(query.arr)) <= self.depth(Some(r_id)) {
            Some(via)
        } else {
            None
        }
    }

    fn slot_reaches(&mut self, st: TypeId, arrtype: Option<TypeId>, byteview: bool) -> bool {
        if !self.holds_plain_ref(st) {
            return false;
        }
        let mut ps = Vec::new();
        self.reached_through_refs(st, &mut ps);
        ps.iter().any(|&pt| {
            arrtype.is_none()
                || arrtype.is_some_and(|at| self.can_contain(at, pt))
                || (byteview
                    && is_u8(&self.ast.types[pt])
                    && arrtype.is_some_and(|at| self.viewable(at)))
        })
    }

    pub fn ref_pointees(&mut self, t: TypeId, out: &mut Vec<TypeId>) {
        match &self.ast.types[t].kind {
            TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } => {
                let loaded = self.load_type(*sub);
                out.push(loaded);
            }
            TypeKind::Slice { sub } => out.push(*sub),
            TypeKind::Array { sub, .. } => {
                let sub = *sub;
                self.ref_pointees(sub, out);
            }
            _ => {
                self.each_field(t, |tc, ft| tc.ref_pointees(ft, out));
            }
        }
    }

    pub fn ref_slots(&mut self, t: TypeId, out: &mut Vec<(TypeId, bool)>) {
        match &self.ast.types[t].kind {
            TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } => {
                let st = self.load_type(*sub);
                let is_slice = matches!(self.ast.types[st].kind, TypeKind::Slice { .. });
                out.push((st, is_slice));
            }
            TypeKind::Slice { sub } => out.push((*sub, false)),
            TypeKind::Array { sub, .. } => {
                let sub = *sub;
                self.ref_slots(sub, out);
            }
            _ => {
                self.each_field(t, |tc, ft| tc.ref_slots(ft, out));
            }
        }
    }

    pub fn refs_beside_tail(&mut self, t: TypeId) -> bool {
        if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
            return false;
        }
        self.any_field(t, |tc, ft| {
            if tc.resizable_array_in(ft).is_some() {
                tc.refs_beside_tail(ft)
            } else {
                tc.holds_plain_ref(ft)
            }
        })
    }

    pub fn can_hold_view_into(&mut self, t: TypeId, arr: Option<TypeId>) -> bool {
        let mut ps = Vec::new();
        self.reached_through_refs(t, &mut ps);
        ps.into_iter().any(|pt| {
            self.class_of(pt) != SizeClass::Resizable
                && (arr.is_none()
                    || arr.is_some_and(|a| self.can_contain(a, pt))
                    || (is_u8(&self.ast.types[pt]) && arr.is_some_and(|a| self.viewable(a))))
        })
    }

    pub fn grow_only_tail(&mut self, t: TypeId) -> bool {
        let Some(arr) = self.resizable_array_in(t) else {
            return false;
        };
        matches!(
            self.ast.types[arr].kind,
            TypeKind::Array {
                akind: ArrayKind::Grow,
                ..
            }
        )
    }

    pub fn is_grow_only_root_var(&mut self, r: VarDefId) -> bool {
        let mut v = Some(r);
        while let Some(vid) = v {
            if self.ast.vardefs[vid].ty.is_some() {
                break;
            }
            v = self.ast.vardefs[vid].class_from;
        }
        let Some(vid) = v else { return false };
        let Some(ty) = self.ast.vardefs[vid].ty else {
            return false;
        };
        let loaded = self.load_type(ty);
        self.grow_only_tail(loaded)
    }

    pub fn note_root_event<P: FnMut(&mut Self, FnSpecId, i32), X: FnMut(&mut Self, FnSpecId)>(
        &mut self,
        root: VarDefId,
        mut param: P,
        mut external: X,
    ) {
        let Some(current) = self.cur_real_frame().spec else {
            return;
        };
        if self.ast.vardefs[root].component_owner.is_some() && self.is_class_root(Some(root)) {
            external(self, current);
            return;
        }
        if self.ast.vardefs[root].ty.is_some() {
            if self.ast.vardefs[root].is_global
                || self.ast.vardefs[root].owner_spec != Some(current)
            {
                external(self, current);
            }
            return;
        }
        for fi in (0..self.frames.len()).rev() {
            let Some(spec) = self.frames[fi].spec else {
                continue;
            };
            let mut found = false;
            let params = self.ast.fnspecs[spec].params.clone();
            let param_count = params.len();
            for (i, &p_var) in params.iter().enumerate() {
                if self.ref_root_of(p_var) == Some(root) {
                    param(self, spec, i as i32);
                    found = true;
                }
                if self.view_class_of(spec, i) == Some(root) {
                    param(self, spec, (param_count + i) as i32);
                    found = true;
                }
            }
            if found {
                if spec != current {
                    external(self, current);
                }
                return;
            }
        }
    }

    pub fn note_shrink(&mut self, root: VarDefId, bound: Option<TypeId>, balance: ShrinkBalance) {
        self.note_root_event(
            root,
            |tc, s, i| {
                if bound.is_some() {
                    note_bound_param(tc, s, i, bound, balance);
                } else {
                    mark_entry(&mut tc.ast.fnspecs[s].record.shrink_params, i, balance);
                }
            },
            |tc, s| {
                if bound.is_some() {
                    note_bound_external(tc, s, root, bound, balance);
                } else {
                    mark_entry(
                        &mut tc.ast.fnspecs[s].record.shrink_externals,
                        root,
                        balance,
                    );
                }
            },
        );
    }
}

fn note_bound_param(
    tc: &mut TypeCheck,
    s: FnSpecId,
    key: i32,
    bound: Option<TypeId>,
    balance: ShrinkBalance,
) {
    let items: Vec<(usize, i32, Option<TypeId>)> = tc.ast.fnspecs[s]
        .record
        .shrink_param_bounds
        .iter()
        .enumerate()
        .map(|(idx, b)| (idx, b.key, b.ty))
        .collect();
    let mut found = None;
    for (idx, k, ty) in items {
        if k == key {
            let same = match (ty, bound) {
                (Some(bt), Some(bd)) => tc.type_eq(bt, bd),
                (None, None) => true,
                _ => false,
            };
            if same {
                found = Some(idx);
                break;
            }
        }
    }
    if let Some(idx) = found {
        let b = &mut tc.ast.fnspecs[s].record.shrink_param_bounds[idx];
        b.balance = b.balance.max(balance);
    } else {
        tc.ast.fnspecs[s]
            .record
            .shrink_param_bounds
            .push(BoundShrink {
                key,
                ty: bound,
                balance,
            });
    }
}

fn note_bound_external(
    tc: &mut TypeCheck,
    s: FnSpecId,
    key: VarDefId,
    bound: Option<TypeId>,
    balance: ShrinkBalance,
) {
    let items: Vec<(usize, VarDefId, Option<TypeId>)> = tc.ast.fnspecs[s]
        .record
        .shrink_external_bounds
        .iter()
        .enumerate()
        .map(|(idx, b)| (idx, b.key, b.ty))
        .collect();
    let mut found = None;
    for (idx, k, ty) in items {
        if k == key {
            let same = match (ty, bound) {
                (Some(bt), Some(bd)) => tc.type_eq(bt, bd),
                (None, None) => true,
                _ => false,
            };
            if same {
                found = Some(idx);
                break;
            }
        }
    }
    if let Some(idx) = found {
        let b = &mut tc.ast.fnspecs[s].record.shrink_external_bounds[idx];
        b.balance = b.balance.max(balance);
    } else {
        tc.ast.fnspecs[s]
            .record
            .shrink_external_bounds
            .push(BoundShrink {
                key,
                ty: bound,
                balance,
            });
    }
}

fn mark_entry<K: Copy + Eq>(entries: &mut Vec<(K, ShrinkBalance)>, key: K, balance: ShrinkBalance) {
    for entry in entries.iter_mut() {
        if entry.0 == key {
            entry.1 = entry.1.max(balance);
            return;
        }
    }
    entries.push((key, balance));
}

impl TypeCheck<'_> {
    /// Whether `r` is the storage behind an `excl` reference parameter of the
    /// running function.
    pub fn excl_param_class(&self, r: VarDefId) -> bool {
        let Some(spec) = self.cur_real_frame().spec else {
            return false;
        };
        self.ast.fnspecs[spec].params.iter().any(|&p| {
            self.ast.vardefs[p].ty.is_some_and(|t| {
                self.ast.types[t].excl && matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            }) && self.ref_root_of(p) == Some(r)
        })
    }
}

impl TypeCheck<'_> {
    /// Whether store event `i` was made in a branch from which no path
    /// reaches the code being checked: an if's then branch while its else
    /// is checked, an earlier match arm while a later one is (§5.1).
    pub fn store_hidden(&self, i: usize) -> bool {
        let Some(e) = self.storeevents.get(i) else {
            return false;
        };
        self.holder_flow.branch_hidden.iter().any(|&(lo, hi, n)| {
            let (a, b) = (self.ast.nodes[n].line, self.ast.nodes[n].end);
            lo <= i
                && i < hi
                && e.at.file_idx == a.file_idx
                && (a.line, a.col) <= (e.at.line, e.at.col)
                && (e.at.line, e.at.col) <= (b.line, b.col)
        })
    }
}
