use crate::ast::types::{fits_int_storage, is_ref_or_slice, is_u8};
use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::exprs_num::implicit_int;
use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn fits_at(&mut self, v: &mut Val, dt: TypeId) -> bool {
        let mut t = v.ty.expect("a checked value has a type");
        if self.binds_ref(v, Some(dt)) {
            self.slot_roots(v);
            let st = self.storage_type(v).unwrap();
            let plain = self.ast.plain_of(st);
            let dt_line = self.ast.types[dt].line;
            let ref_t = self.ast.ref_to(plain, dt_line, false);
            self.ast.types[ref_t].cq = !v.prov.writable;
            v.ty = Some(ref_t);
            t = ref_t;
            v.lvalue = false;
        }
        if self.temp_binds_const_ref(v, dt) {
            let dt_line = self.ast.types[dt].line;
            let ref_t = self.ast.ref_to(t, dt_line, false);
            self.ast.types[ref_t].cq = true;
            let tr = self.temp_root();
            v.prov.roots.set(Some(tr), true, None, false);
            v.prov.writable = false;
            v.ty = Some(ref_t);
            t = ref_t;
            if let Some(n) = self.fitnode {
                self.ast.surface.temp_refs.insert(n);
            }
        }
        if v.isnull {
            if matches!(
                self.ast.types[dt].kind,
                TypeKind::Ref { optional: true, .. }
            ) {
                v.ty = Some(dt);
                return true;
            }
            let dt_str = self.type_str(dt);
            self.fitfail = format!("null is only a value of optional types, not {dt_str}");
            return false;
        }
        if matches!(self.ast.types[dt].kind, TypeKind::Slice { .. }) {
            let dt_sub = match &self.ast.types[dt].kind {
                TypeKind::Slice { sub } => *sub,
                _ => unreachable!(),
            };
            let at = match self.ast.types[t].ref_sub() {
                Some(sub)
                    if self.ast.types[t].is_plain_ref()
                        && matches!(self.ast.types[sub].kind, TypeKind::Array { .. }) =>
                {
                    sub
                }
                _ => t,
            };
            if let TypeKind::Array { sub: arr_sub, .. } = self.ast.types[at].kind
                && self.type_eq(arr_sub, dt_sub)
            {
                if at != t {
                    v.clear_reads();
                }
                let dt_line = self.ast.types[dt].line;
                let slice_t = self.ast.slice_of(arr_sub, dt_line);
                self.ast.types[slice_t].cq = !v.prov.writable;
                v.ty = Some(slice_t);
                t = slice_t;
                v.lvalue = false;
                v.prov.reusable = 0;
            }
        }
        let dt_is_rs = is_ref_or_slice(&self.ast.types[dt]);
        let t_is_rs = is_ref_or_slice(&self.ast.types[t]);
        if dt_is_rs && t_is_rs && !v.prov.writable && !self.ast.types[dt].cq && self.constslot {
            let kind_str = if matches!(self.ast.types[dt].kind, TypeKind::Slice { .. }) {
                "slice"
            } else {
                "reference"
            };
            let (t_str, dt_str) = (self.type_str(t), self.type_str(dt));
            let ro_inst = if self.ast.types[t].cq {
                ""
            } else {
                " (read-only in this instantiation)"
            };
            self.fitfail = format!(
                "storing a read-only {kind_str} of type {t_str}{ro_inst} in a slot of type {dt_str} (§9.5); declare the slot const"
            );
            return false;
        }
        let holder = !dt_is_rs && !t_is_rs && self.holds_plain_ref(dt);
        // A relative reference is an offset into its pool, which the pool
        // check below judges (§3.9).
        let relative = matches!(
            self.ast.types[dt].kind,
            TypeKind::Ref {
                len_storage: Some(_),
                ..
            }
        );
        if ((dt_is_rs && t_is_rs) || holder) && !relative && !self.curdst.roots.none() {
            let roots = if holder {
                self.contents_of(v)
            } else {
                v.as_roots().clone()
            };
            let reached = self.curdst.reached.unwrap_or(dt);
            let dsts = self.shrink_targets(
                &self.curdst.roots.clone(),
                Some(reached),
                self.curdst.slot,
                false,
            );
            for a in &roots.alts {
                for d in &dsts {
                    if self.depth(a.root) <= self.depth(d.root) {
                        continue;
                    }
                    // Read back through a parameter from a local holder of
                    // its caller's with a single recorded target root, it
                    // keeps that root (§9.5 rule 3, caller precision).
                    if let Some(held) = self.caller_precise_held(a)
                        && self.depth(held) <= self.depth(d.root)
                    {
                        continue;
                    }
                    let a_name = a
                        .root
                        .map(|r| self.ast.vardefs[r].name.clone())
                        .unwrap_or_else(|| "static data".to_string());
                    let mut fail = format!(
                        "storing a reference rooted at {a_name}, which does not outlive the destination"
                    );
                    if !self.curdst.roots.exact() {
                        let d_str = self.target_str(d);
                        fail.push_str(&format!(
                            ": it is reached through a reference that may point into {d_str}"
                        ));
                    }
                    fail.push_str(" (§9.2)");
                    self.fitfail = fail;
                    return false;
                }
            }
            if let Some(fail) = self.excl_param_view_escape(&roots, &dsts) {
                self.fitfail = fail;
                return false;
            }
            let is_global_dst = self
                .curdst
                .roots
                .root(&self.ast.vardefs)
                .is_some_and(|r| self.ast.vardefs[r].is_global);
            if !self.curdst.varbind || self.curdst.roots.none() || is_global_dst {
                let mut reach = false;
                if let Some(gs) = self.stored_into_grow_shrink(v, &roots, t, holder, &mut reach) {
                    let wording = match self.rebind_store() {
                        // Through a reference to the slice variable: what
                        // it views now, its rebind (§5.2).
                        Some((true, _)) => false,
                        // From a nested function: at the call that stores.
                        Some((false, v)) => {
                            if let Some(call) = self.frames.last().and_then(|f| f.call) {
                                let callee = self.callee_written(call);
                                let msg = self.never_stored_error(gs, false, reach);
                                let (vn, rest) = (
                                    &self.ast.vardefs[v].name,
                                    msg.strip_prefix("storing ").unwrap_or(&msg),
                                );
                                let msg = format!("calling {callee} stores {vn}, {rest}");
                                self.error(call, msg);
                            }
                            false
                        }
                        None => Self::may_point_wording(&roots, gs),
                    };
                    self.fitfail = self.never_stored_error(gs, wording, reach);
                    return false;
                }
            }
            let spec = self.cur_real_frame().spec;
            // Into the activation's own local: the variable itself, or a
            // field of a local value, which lives no longer than it (§7.8).
            let ownvar = self.curdst.roots.exact()
                && self.curdst.roots.root(&self.ast.vardefs).is_some_and(|r| {
                    let vd = &self.ast.vardefs[r];
                    vd.owner_spec == spec
                        && (self.curdst.varbind
                            || (!vd.is_param
                                && !vd.ty.is_some_and(|t| is_ref_or_slice(&self.ast.types[t]))))
                });
            if let Some(spec_id) = spec
                && !ownvar
                && !self.cycle_storable_roots(&roots)
                && {
                    let sf = self.ast.fnspecs[spec_id].sf;
                    self.ast.fnspecs[spec_id].in_cycle || self.fn_is_rec(sf)
                }
            {
                let sf = self.ast.fnspecs[spec_id].sf;
                let joined = if !self.fn_is_rec(sf) && self.ast.fnspecs[spec_id].joined_at.line > 0
                {
                    let (sf_name, wh) = (
                        &self.ast.functions[sf].name,
                        self.where_line(self.ast.fnspecs[spec_id].joined_at),
                    );
                    format!("{sf_name} calls into its recursive cycle at {wh}")
                } else {
                    String::new()
                };
                for a in &roots.alts {
                    if self.cycle_storable(a.root) || self.thread_storable(a.root) {
                        continue;
                    }
                    self.fitfail = self.cycle_store_error(a.root, &joined);
                    return false;
                }
                for d in &dsts {
                    if self.threaded_chain(d.root) {
                        continue;
                    }
                    self.fitfail = self.cycle_store_error(d.root, &joined);
                    return false;
                }
            }
            if !self.curdst.varbind {
                for d in &dsts {
                    let Some(d_root) = d.root else { continue };
                    if holder {
                        let is_lit = self.fitnode.is_some_and(|fn_id| {
                            matches!(
                                self.ast.nodes[fn_id].kind,
                                NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. }
                            )
                        });
                        if !is_lit {
                            self.record_store(
                                d_root,
                                &roots,
                                v.prov.byte_view,
                                (None, v.holderfrom, Some(reached)),
                                (d.bound, false, false),
                            );
                        }
                    } else {
                        let pointee = self.pointee_of(t);
                        let is_ref_to_slice =
                            matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                                && matches!(self.ast.types[pointee].kind, TypeKind::Slice { .. });
                        self.record_store(
                            d_root,
                            &roots,
                            v.prov.byte_view,
                            (Some(pointee), None, Some(reached)),
                            (d.bound, self.curdst.slot, is_ref_to_slice),
                        );
                        if self.curdst.slot
                            && let Some(fn_id) = self.fitnode
                        {
                            let via = if self.curdst.roots.exact() {
                                " through a reference"
                            } else {
                                " through a reference that may name it"
                            };
                            self.store_into_slot(fn_id, Some(d_root), d.bound, Some(dt), v, via);
                        }
                    }
                }
            } else if self.curdst.roots.exact() && is_global_dst {
                let root_vd = self.curdst.roots.root(&self.ast.vardefs).unwrap();
                let pointee = self.pointee_of(t);
                let fit_line = self
                    .fitnode
                    .map(|fn_id| self.ast.nodes[fn_id].line)
                    .unwrap_or_default();
                self.note_global_binding(
                    root_vd,
                    &roots,
                    v.prov.byte_view,
                    Some(pointee),
                    fit_line,
                );
            }
        }
        let same_type = if is_ref_or_slice(&self.ast.types[dt]) {
            self.type_eq(t, dt)
        } else {
            self.top_const_eq(t, dt)
        };
        if same_type {
            v.ty = Some(dt);
            return true;
        }
        match self.ast.types[dt].kind.clone() {
            TypeKind::PrimInt(dt_storage) => {
                let TypeKind::PrimInt(t_storage) = self.ast.types[t].kind else {
                    return false;
                };
                if let Some(dt_ix) = &self.ast.types[dt].ix.clone() {
                    if let Some(t_ix) = &self.ast.types[t].ix
                        && t_ix.arr == dt_ix.arr
                        && (dt_ix.upto || !t_ix.upto)
                        && implicit_int(t_storage, dt_storage)
                    {
                        v.ty = Some(dt);
                        return true;
                    }
                    let (dt_str, t_str) = (self.type_str(dt), self.type_str(t));
                    let const_str = if v.ck == ConstKind::Int || v.litint {
                        " constant"
                    } else {
                        ""
                    };
                    let arr_name = dt_ix
                        .arr
                        .map(|a| self.ast.vardefs[a].name.clone())
                        .unwrap_or_default();
                    self.fitfail = format!(
                        "expected a value of type {dt_str}, got {t_str}{const_str} (only `x as {dt_str}` makes one, checking x against {arr_name}.len, §3.11)"
                    );
                    return false;
                }
                if v.r#unsized {
                    let fit_line = self
                        .fitnode
                        .map(|fn_id| self.ast.nodes[fn_id].line)
                        .unwrap_or_default();
                    self.record_lit_adapt(v, dt, fit_line);
                    v.ty = Some(dt);
                    return true;
                }
                if v.flexint && dt_storage != IntStorage::Varint {
                    if Self::flex_fits(v, dt_storage) {
                        v.ty = Some(dt);
                        return true;
                    }
                    self.fitfail = self.consts_no_fit(v, dt);
                    return false;
                }
                if v.ck == ConstKind::Int || (v.litint && dt_storage != IntStorage::Varint) {
                    let fits = if v.litint {
                        Self::consts_fit(v, dt_storage)
                    } else {
                        fits_int_storage(v.ival, v.uns, dt_storage)
                    };
                    if fits {
                        v.ty = Some(dt);
                        return true;
                    }
                    self.fitfail = self.consts_no_fit(v, dt);
                    return false;
                }
                if dt_storage == IntStorage::Varint {
                    if t_storage != IntStorage::U64 && t_storage != IntStorage::Varint {
                        v.ty = Some(dt);
                        return true;
                    }
                    return false;
                }
                if implicit_int(t_storage, dt_storage) {
                    v.ty = Some(dt);
                    return true;
                }
                false
            }
            TypeKind::PrimFloat { is_f32: dt_f32 } => {
                if matches!(self.ast.types[t].kind, TypeKind::PrimInt(..)) {
                    self.int_to_float(v, dt);
                    return true;
                }
                let TypeKind::PrimFloat { .. } = self.ast.types[t].kind else {
                    return false;
                };
                // f64 to f64 took the same-type shortcut above.
                if dt_f32 && !self.lit_float(v) {
                    return false;
                }
                if v.r#unsized {
                    let fit_line = self
                        .fitnode
                        .map(|fn_id| self.ast.nodes[fn_id].line)
                        .unwrap_or_default();
                    self.record_lit_adapt(v, dt, fit_line);
                }
                v.ty = Some(dt);
                true
            }
            TypeKind::Array {
                akind: dt_akind,
                sub: dt_sub,
                ..
            } => {
                let selem = match self.ast.types[t].kind {
                    TypeKind::Array { sub, .. } => sub,
                    TypeKind::Slice { sub } => sub,
                    _ => return false,
                };
                // An untyped `[]` reaching a typed slot took the slot's
                // element type when it was checked.
                if dt_akind == ArrayKind::Fixed || !self.type_eq(selem, dt_sub) {
                    return false;
                }
                v.ty = Some(dt);
                true
            }
            TypeKind::Slice { sub: dt_sub } => {
                if let TypeKind::Slice { sub: t_sub } = self.ast.types[t].kind
                    && self.type_eq(t_sub, dt_sub)
                {
                    v.ty = Some(dt);
                    return true;
                }
                false
            }
            TypeKind::Ref {
                sub: dt_sub,
                optional: dt_optional,
                len_storage: dt_len_storage,
                pool: dt_pool,
                ..
            } => {
                let TypeKind::Ref {
                    sub: t_sub,
                    optional: t_optional,
                    len_storage: t_len_storage,
                    ..
                } = self.ast.types[t].kind.clone()
                else {
                    return false;
                };
                if !self.type_eq(t_sub, dt_sub) || t_len_storage.is_some() {
                    return false;
                }
                if dt_len_storage.is_some() {
                    if t_optional && !dt_optional {
                        return false;
                    }
                    let nullalt = |a: &RootAlt| -> bool {
                        a.root.is_none()
                            && a.exact
                            && t_optional
                            && (v.prov.writable || !is_u8(&self.ast.types[t_sub]))
                    };
                    let mut links = Roots::default();
                    for a in &v.prov.roots.alts {
                        if !nullalt(a) {
                            links.add_alt(*a);
                        }
                    }
                    if links.none() || (dt_pool.is_none() && self.curdst.unknown) {
                        v.ty = Some(dt);
                        return true;
                    }
                    let want = dt_pool.or_else(|| self.curdst.roots.root(&self.ast.vardefs));
                    let links_root = links.root(&self.ast.vardefs);
                    let have_pool = dt_pool.is_some_and(|p| self.pools_of(links_root).contains(&p));
                    let fits = if let Some(p) = dt_pool {
                        want.is_some()
                            && links.exact()
                            && (have_pool || self.borrowed_pool_at(p, links_root))
                    } else {
                        let curdst = self.curdst.clone();
                        let fitnode = self.fitnode.unwrap_or(0);
                        let recrel = self.recordingrelative;
                        self.relative_destination(&links, &curdst, fitnode, recrel, false)
                    };
                    if !fits {
                        let why = if links.exact() {
                            String::new()
                        } else {
                            self.read_back_why(&links)
                        };
                        let l_root = links.root(&self.ast.vardefs);
                        let vroot = l_root
                            .map(|r| self.ast.vardefs[r].name.clone())
                            .unwrap_or_else(|| "static data".to_string());
                        let prefix = if let Some(p) = dt_pool {
                            let want_name = &self.ast.vardefs[p].name;
                            format!(
                                "a relative reference in {want_name} must point into {want_name} (§3.9); "
                            )
                        } else {
                            "a relative reference must point within the same root as its location (§3.9); ".to_string()
                        };
                        let suffix = if !why.is_empty() {
                            why
                        } else if !links.exact() {
                            format!(
                                "this reference's root is not known exactly, only that it outlives {vroot}"
                            )
                        } else {
                            format!("this reference is rooted at {vroot}")
                        };
                        self.fitfail = format!("{prefix}{suffix}");
                        return false;
                    }
                    v.ty = Some(dt);
                    return true;
                }
                if dt_optional && !t_optional {
                    v.ty = Some(dt);
                    return true;
                }
                if dt_optional == t_optional {
                    v.ty = Some(dt);
                    return true;
                }
                false
            }
            TypeKind::Enum { .. } => {
                let adt = match &self.ast.types[t].kind {
                    // A variant's ADT is an enum.
                    TypeKind::Variant { adt, .. } => Some(*adt),
                    TypeKind::Enum { .. } => Some(t),
                    _ => None,
                };
                let Some(adt) = adt else {
                    return false;
                };
                if !self.same_adt(adt, dt) {
                    return false;
                }
                let (varmode, allfixed) = match self.ast.types[dt].kind {
                    TypeKind::Enum { varmode, .. } => {
                        let inst_id = self.get_enum_inst(dt);
                        (varmode, self.ast.enuminsts[inst_id].all_fixed)
                    }
                    _ => return false,
                };
                // Invalid concrete declarations are diagnosed before fitting.
                // A speculative generic candidate may still have this shape.
                if !varmode && !allfixed {
                    return false;
                }
                v.ty = Some(dt);
                true
            }
            _ => false,
        }
    }

    /// A borrow derived from an `excl` parameter stored into another
    /// parameter's storage (§9.7): a lower-right one only where the
    /// parameters' lifetime labels establish that the `excl` one's lifetime
    /// is at least the other's. (`excl_param_escape` rejects storing the
    /// `excl` borrow itself.)
    fn excl_param_view_escape(&mut self, roots: &Roots, dsts: &[ShrinkTarget]) -> Option<String> {
        let spec = self.cur_real_frame().spec?;
        let sf = self.ast.fnspecs[spec].sf;
        let params = self.ast.fnspecs[spec].params.clone();
        let label = |tc: &Self, p: VarDefId| -> Option<String> {
            let name = &tc.ast.vardefs[p].name;
            let decl = tc.ast.functions[sf]
                .params
                .iter()
                .find(|q| &q.name == name)?;
            tc.ast.surface.type_lifetime.get(&decl.ty?).cloned()
        };
        let is_ref = |tc: &Self, p: VarDefId| {
            tc.ast.vardefs[p]
                .ty
                .is_some_and(|ty| is_ref_or_slice(&tc.ast.types[ty]))
        };
        for &p in &params {
            if !is_ref(self, p)
                || !self.ast.vardefs[p]
                    .ty
                    .is_some_and(|ty| self.ast.types[ty].excl)
            {
                continue;
            }
            let Some(pr) = self.ref_root_of(p) else {
                continue;
            };
            if !roots.alts.iter().any(|a| a.root == Some(pr)) {
                continue;
            }
            for &q in &params {
                if q == p || !is_ref(self, q) {
                    continue;
                }
                let Some(qr) = self.ref_root_of(q) else {
                    continue;
                };
                if qr == pr || !dsts.iter().any(|d| d.root == Some(qr)) {
                    continue;
                }
                let (pn, qn) = (
                    self.ast.vardefs[p].name.clone(),
                    self.ast.vardefs[q].name.clone(),
                );
                let bounded = label(self, p).zip(label(self, q)).is_some_and(|(a, b)| {
                    self.ast.surface.fn_lifetime_outlives.contains(&(sf, a, b))
                });
                if !bounded {
                    return Some(format!(
                        "a borrow of the excl parameter {pn} cannot escape into {qn}'s storage: no lifetime labels establish that {pn}'s lifetime is at least {qn}'s (§9.7)"
                    ));
                }
            }
        }
        None
    }

    /// The single root the caller's holder behind parameter class root
    /// `a.root` recorded, when `a` was read back out of it in a function
    /// outside any recursive cycle (§9.5 rule 3).
    fn caller_precise_held(&self, a: &RootAlt) -> Option<Option<VarDefId>> {
        let r = a.root?;
        if !a.classread || !self.is_class_root(Some(r)) {
            return None;
        }
        let h = self.ast.vardefs[r].class_from?;
        let hd = &self.ast.vardefs[h];
        if hd.is_global || hd.ty.is_none_or(|t| is_ref_or_slice(&self.ast.types[t])) {
            return None;
        }
        let spec = self.cur_real_frame().spec?;
        let sf = self.ast.fnspecs[spec].sf;
        if self.ast.fnspecs[spec].in_cycle || self.fn_is_rec(sf) {
            return None;
        }
        let c = &hd.contents;
        (!c.unknown && c.alts.len() == 1).then(|| c.alts[0].root)
    }
}
