use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn call_result(&mut self, c: NodeId, spec: FnSpecId, argvals: &mut [Val]) -> Val {
        self.ast.nodes[c]
            .call_info
            .get_or_insert_with(Box::default)
            .ret_types = self.ast.fnspecs[spec].rets.clone();
        self.lastcallrets.clear();
        let has_rec = self.record_of(spec).is_some();
        let in_prog = self.ast.fnspecs[spec].in_progress;
        let mut unkeyed = false;
        let n_params = self.ast.fnspecs[spec].params.len().min(argvals.len());
        for (p, av) in argvals.iter().take(n_params).enumerate() {
            if !in_prog {
                break;
            }
            let pt = self.ast.fnspecs[spec].arg_types[p];
            let is_ros = self.ast.types[pt].is_ref_or_slice();
            let holds_ref = self.holds_plain_ref(pt);
            if (is_ros || holds_ref)
                && self.ast.fnspecs[spec]
                    .roots
                    .get(p)
                    .is_some_and(|r| r.cls == 0)
                && self
                    .class_arg_roots(pt, av)
                    .root(&self.ast.vardefs)
                    .is_some()
            {
                unkeyed = true;
            }
        }
        for i in 0..self.ast.fnspecs[spec].rets.len() {
            let ret_ty = self.ast.fnspecs[spec].rets[i];
            let mut v = Val {
                ty: Some(ret_ty),
                ..Default::default()
            };
            let is_ros = self.ast.types[ret_ty].is_ref_or_slice();
            let holder = !is_ros && self.holds_plain_ref(ret_ty);
            if is_ros || holder {
                let ri = self
                    .record_of(spec)
                    .and_then(|r| r.ret_roots.get(i))
                    .cloned()
                    .unwrap_or_default();
                let backedge = in_prog;
                if backedge && holder && unkeyed {
                    let depth = self.cur_depth();
                    let t = self
                        .ast
                        .new_var_def("<recursive result>".to_string(), Line::default());
                    self.ast.vardefs[t].depth = depth;
                    self.ast.vardefs[t].owner_spec = self.cur_real_frame().spec;
                    self.ast.vardefs[t].grow_shrink = true;
                    v.set(Some(t), false, None, false);
                } else {
                    let mut first = true;
                    for alt in &ri.alts.alts {
                        let m = self.ret_alt_val(spec, alt, argvals, ret_ty, c);
                        v = if first {
                            m
                        } else {
                            self.merge_vals(&v, true, &m, true, c, true)
                        };
                        first = false;
                    }
                    for &p in &ri.params {
                        let (Some(a), Some(&pt)) =
                            (argvals.get(p), self.ast.fnspecs[spec].arg_types.get(p))
                        else {
                            continue;
                        };
                        // Returned as it is: a slice as a slice, a reference
                        // as a reference (not read through one).
                        let same = match (&self.ast.types[pt].kind, &self.ast.types[ret_ty].kind) {
                            (TypeKind::Slice { .. }, TypeKind::Slice { .. }) => true,
                            (TypeKind::Ref { sub: a, .. }, TypeKind::Ref { sub: b, .. }) => {
                                !self.ast.types[*a].is_ref_or_slice()
                                    && !self.ast.types[*b].is_ref_or_slice()
                            }
                            _ => false,
                        };
                        if !same {
                            continue;
                        }
                        let mut m = Val {
                            ty: Some(ret_ty),
                            ..Default::default()
                        };
                        m.take_alts(&a.prov.roots);
                        m.prov.writable = a.prov.writable;
                        m.prov.const_path = a.prov.const_path;
                        v = if first {
                            m
                        } else {
                            self.merge_vals(&v, true, &m, true, c, true)
                        };
                        first = false;
                    }
                    if first {
                        if !has_rec || ri.alts.unknown {
                            v.set_unknown();
                        }
                        v.prov.writable = true;
                    }
                    v.prov.writable = v.prov.writable && ri.writable;
                    if is_ros {
                        v.prov.const_path |= !ri.writable;
                    }
                }
                v.prov.writable = v.prov.writable && !self.ast.types[ret_ty].cq;
                v.prov.const_path |= self.ast.types[ret_ty].cq;
                let mut u8view = false;
                if backedge {
                    let mut ps = Vec::new();
                    if holder {
                        self.ref_pointees(ret_ty, &mut ps);
                    } else {
                        ps.push(self.pointee_of(ret_ty));
                    }
                    for pt in ps {
                        if matches!(
                            self.ast.types[pt].kind,
                            TypeKind::PrimInt(crate::token::IntStorage::U8)
                        ) {
                            u8view = true;
                        }
                    }
                }
                v.prov.byte_view = v.prov.byte_view || ri.byte_view || u8view;
                v.prov.fresh_view = !holder && (v.prov.fresh_view || ri.fresh_view || u8view);
                if backedge {
                    v.clear_reads();
                }
                if holder {
                    v.contents = v.as_roots().clone();
                    v.holderset = true;
                    let tr = self.temp_root();
                    v.set(Some(tr), false, None, false);
                    v.prov.writable = false;
                }
            } else {
                let tr = self.temp_root();
                v.set(Some(tr), false, None, false);
                v.prov.writable = false;
            }
            self.lastcallrets.push(v);
        }
        if self.ast.fnspecs[spec].rets.is_empty() {
            return self.void_val();
        }
        self.lastcallrets[0].clone()
    }

    pub fn return_through_calls(&mut self, v: &mut Val, tf: usize, r: NodeId) {
        let isrs = v.ty.is_some_and(|t| self.ast.types[t].is_ref_or_slice());
        if !isrs && !v.ty.is_some_and(|t| self.holds_plain_ref(t)) {
            return;
        }
        let mut mapped = Val {
            ty: v.ty,
            ..Default::default()
        };
        let init_roots = if isrs {
            v.as_roots().clone()
        } else {
            self.contents_of(v)
        };
        mapped.take_alts(&init_roots);
        mapped.prov.writable = true;
        mapped.prov.const_path = v.prov.const_path;
        for k in (tf + 1..self.frames.len()).rev() {
            let s = self.frames[k].spec;
            if self.frames[k].isfunval || s.is_none() || s == self.frames[tf].spec {
                continue;
            }
            let s_id = s.unwrap();
            self.ast.fnspecs[s_id].stores_out = true;
            let class_roots = self.ast.fnspecs[s_id].class_roots.clone();
            let classof =
                |a: &RootAlt| -> bool { a.root.is_some_and(|rt| class_roots.contains(&rt)) };
            for a in &mapped.prov.roots.alts {
                if let Some(root_vd) = a.root
                    && self.ast.vardefs[root_vd].owner_spec == Some(s_id)
                {
                    let rname = &self.ast.vardefs[root_vd].name;
                    let sf_name = &self.ast.functions[self.ast.fnspecs[s_id].sf].name;
                    self.error(r, format!("returning a reference rooted in {rname}, which dies with the call of {sf_name} that this return leaves (§7.9)"));
                }
            }
            if !mapped.prov.roots.alts.iter().any(&classof) {
                continue;
            }
            let mut out = Val::default();
            let mut first = true;
            let argvals = self.frames[k].argvals.clone();
            for a in &mapped.prov.roots.alts {
                let m = if classof(a)
                    && let Some(avs) = argvals.as_ref()
                {
                    let m_ty = mapped.ty.unwrap_or(self.ast.void_type);
                    self.ret_alt_val(s_id, a, avs, m_ty, r)
                } else {
                    let mut m = Val {
                        ty: mapped.ty,
                        ..Default::default()
                    };
                    m.prov.roots.alts.push(*a);
                    m.prov.writable = true;
                    m
                };
                out = if first {
                    m
                } else {
                    self.merge_vals(&out, true, &m, true, r, true)
                };
                first = false;
            }
            if let Some(left) = out.prov.roots.alts.iter().find(|a| classof(a)) {
                let rname = left
                    .root
                    .map(|rt| self.ast.vardefs[rt].name.clone())
                    .unwrap_or_default();
                let sf_name = &self.ast.functions[self.ast.fnspecs[s_id].sf].name;
                self.error(r, format!("returning a reference rooted at parameter {rname} of {sf_name}, whose call this return leaves (§7.9)"));
            }
            out.prov.roots.unknown = out.prov.roots.unknown || mapped.prov.roots.unknown;
            out.prov.writable = out.prov.writable && mapped.prov.writable;
            out.prov.const_path |= mapped.prov.const_path;
            out.prov.byte_view = out.prov.byte_view || mapped.prov.byte_view;
            out.prov.fresh_view = out.prov.fresh_view || mapped.prov.fresh_view;
            mapped = out;
        }
        v.prov.byte_view = v.prov.byte_view || mapped.prov.byte_view;
        if !isrs {
            v.contents = mapped.as_roots().clone();
            v.holderset = true;
            return;
        }
        v.take_alts(&mapped.prov.roots);
        v.prov.writable = v.prov.writable && mapped.prov.writable;
        v.prov.const_path |= mapped.prov.const_path;
        v.prov.fresh_view = v.prov.fresh_view || mapped.prov.fresh_view;
    }

    pub fn result_layout_fits(&mut self, from: TypeId, to: impl Into<Option<TypeId>>) -> bool {
        let Some(to) = to.into() else {
            return true;
        };
        if to == self.ast.void_type || self.top_const_eq(from, to) {
            return true;
        }
        if let TypeKind::Variant { adt, .. } = self.ast.types[from].kind
            && matches!(self.ast.types[to].kind, TypeKind::Enum { .. })
        {
            return self.same_adt(adt, to);
        }
        false
    }

    pub fn relative_destination(
        &mut self,
        source: &Roots,
        dest: impl std::borrow::Borrow<Dest>,
        at: NodeId,
        record: bool,
        forwarding: bool,
    ) -> bool {
        let dest = dest.borrow();
        if source.none() || dest.unknown {
            return true;
        }
        if !source.exact() || (dest.result.is_none() && !dest.roots.exact()) {
            return false;
        }
        let mut roots = source.clone();
        let mut spec = self.cur_real_frame().spec;
        if dest.result.is_some() && dest.result != spec {
            let target = self.frame_of_spec(dest.result);
            if target < 0 {
                return false;
            }
            let target_u = target as usize;
            for k in (target_u + 1..=self.real_frame_index()).rev() {
                let s = self.frames[k].spec;
                if self.frames[k].isfunval || s.is_none() || s == dest.result {
                    continue;
                }
                let s_id = s.unwrap();
                if record {
                    self.ast.fnspecs[s_id].stores_out = true;
                }
                for a in &roots.alts {
                    if self.is_temp(a.root)
                        || (a.root.is_some()
                            && self.ast.vardefs[a.root.unwrap()].owner_spec == Some(s_id))
                    {
                        return false;
                    }
                }
                let Some(argvals) = self.frames[k].argvals.clone() else {
                    continue;
                };
                let mut mapped = Roots::default();
                let void_t = self.ast.void_type;
                for a in &roots.alts {
                    let v = self.ret_alt_val(s_id, a, &argvals, void_t, at);
                    mapped.add(v.as_roots());
                }
                roots = mapped;
            }
            spec = dest.result;
            if !roots.exact() {
                return false;
            }
        }
        let have = roots.root(&self.ast.vardefs);
        let want = dest.roots.root(&self.ast.vardefs);
        let same = dest.result.is_none()
            && have.is_some()
            && want.is_some()
            && (have == want || self.same_pool_root(have, want));
        if same {
            if record && dest.track_used {
                self.curdst.used = true;
            }
            return true;
        }
        if dest.result.is_none() && !dest.track_used && !forwarding {
            return false;
        }
        let local = |tc: &Self, r: Option<VarDefId>| -> bool {
            tc.is_temp(r)
                || (r.is_some()
                    && tc.ast.vardefs[r.unwrap()].owner_spec == spec
                    && !tc.ast.vardefs[r.unwrap()].is_global)
        };
        if spec.is_none()
            || have.is_none()
            || local(self, have)
            || (dest.result.is_none() && local(self, want))
        {
            return false;
        }
        if dest.result.is_none() && !self.is_class_root(have) && !self.is_class_root(want) {
            return false;
        }
        if !record {
            return true;
        }
        if dest.track_used {
            self.curdst.used = true;
        }
        let mut rs = RelativeStore {
            source: Roots::default(),
            destination: Roots::default(),
            result: -1,
        };
        rs.source.set(have, true, None, false);
        if dest.result.is_some() {
            rs.result = dest.resultindex as i32;
        } else {
            rs.destination.set(want, true, None, false);
        }
        let spec_id = spec.unwrap();
        let exists = self.ast.fnspecs[spec_id]
            .record
            .relative_stores
            .iter()
            .any(|s| {
                s.result == rs.result && s.source == rs.source && s.destination == rs.destination
            });
        if !exists {
            self.ast.fnspecs[spec_id].record.relative_stores.push(rs);
        }
        true
    }

    pub fn check_callee_relative(&mut self, call: NodeId, spec: FnSpecId, args: &[Val]) {
        if !self.reachable {
            return;
        }
        let Some(rec) = self.record_of(spec) else {
            return;
        };
        let stores = rec.relative_stores.clone();
        for s in &stores {
            let mut source = Roots::default();
            for a in &s.source.alts {
                let v = self.ret_alt_val(spec, a, args, self.ast.void_type, call);
                source.add(v.as_roots());
            }
            let mut dest = Dest::default();
            if s.result < 0 {
                let mut dest_roots = Roots::default();
                for a in &s.destination.alts {
                    let v = self.ret_alt_val(spec, a, args, self.ast.void_type, call);
                    dest_roots.add(v.as_roots());
                }
                dest = Dest::from_roots(dest_roots, false, None);
            } else {
                let i = s.result as usize;
                if i < self.callresultdsts.len() {
                    dest = self.callresultdsts[i].clone();
                } else if self.callforwarding
                    && !self.callresultdsts.is_empty()
                    && self.callresultdsts[0].result.is_some()
                {
                    dest = self.callresultdsts[0].clone();
                    dest.resultindex += s.result as usize;
                }
                if dest.fill {
                    self.error(call, "a result containing relative links to its destination cannot be a resize fill value, which is constructed once and copied");
                }
                let mut want = if i == 0 { self.callresulttype } else { None };
                if want.is_none()
                    && let Some(r_spec) = dest.result
                    && dest.resultindex < self.ast.fnspecs[r_spec].rets.len()
                {
                    want = Some(self.ast.fnspecs[r_spec].rets[dest.resultindex]);
                }
                if i < self.ast.fnspecs[spec].rets.len() {
                    let ret_ty = self.ast.fnspecs[spec].rets[i];
                    if !self.result_layout_fits(ret_ty, want) {
                        self.error(call, "a result containing relative links to its destination cannot change representation; return the receiver's type");
                    }
                }
            }
            if !self.relative_destination(&source, &dest, call, true, true) {
                let target = source
                    .root(&self.ast.vardefs)
                    .map(|r| self.ast.vardefs[r].name.clone())
                    .unwrap_or_else(|| "static data".to_string());
                let receiver = if let Some(r_spec) = dest.result {
                    let sf = self.ast.fnspecs[r_spec].sf;
                    let sf_name = &self.ast.functions[sf].name;
                    format!("result {} of {sf_name}", dest.resultindex + 1)
                } else if let Some(r) = dest.roots.root(&self.ast.vardefs) {
                    self.ast.vardefs[r].name.clone()
                } else {
                    "a temporary or argument slot".to_string()
                };
                let spec_sf_name = &self.ast.functions[self.ast.fnspecs[spec].sf].name;
                self.error(call, format!("a relative reference must point within the same root as its location (§3.9); call of {spec_sf_name} links a target rooted at {target} to receiving storage {receiver}"));
            }
        }
    }

    pub fn subst_env(&mut self, t: TypeId, env: Option<FnSpecId>) -> TypeId {
        let mut f = Frame::new();
        f.lexspec = env;
        f.lexframe = -1;
        f.scopebase = self.scopes.len();
        f.varbase = self.vars.len();
        self.frames.push(f);
        let r = self.subst(t);
        self.frames.pop();
        r
    }
}
