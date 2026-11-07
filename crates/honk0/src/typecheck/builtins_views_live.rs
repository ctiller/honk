use std::collections::HashSet;

use super::state::*;
use crate::ast::*;

struct LiveViewCtx<'a> {
    at: NodeId,
    prefix: &'a str,
    root: VarDefId,
    what: &'a str,
    growonly: bool,
    bound: Option<TypeId>,
    current: FnSpecId,
    arrtype: Option<TypeId>,
}

struct LiveViewsQuery<'a> {
    p: &'a Prov,
    t: TypeId,
    slotonly: bool,
    isvar: bool,
    inplace: bool,
    base: Option<VarDefId>,
    growonly: bool,
    arrtype: Option<TypeId>,
}

pub struct StoredViewEvent {
    pub r: Option<VarDefId>,
    pub exact: bool,
    pub pointee: Option<TypeId>,
    pub sliceref: bool,
    pub byteview: bool,
    pub ht: TypeId,
}

pub struct HeldViewsQuery<'a> {
    pub p: &'a Prov,
    pub held: TypeId,
    pub isvar: bool,
    pub temps: Option<&'a TempHolds>,
    pub base: Option<VarDefId>,
    pub arrtype: Option<TypeId>,
}

impl<'a> TypeCheck<'a> {
    pub fn note_live_views(
        &mut self,
        at: NodeId,
        prefix: &str,
        root: VarDefId,
        what: &str,
        growonly: bool,
        bound: Option<TypeId>,
    ) {
        let Some(current) = self.cur_real_frame().spec else {
            return;
        };
        if self.ast.vardefs[root].ty.is_some()
            && !self.ast.vardefs[root].is_global
            && self.ast.vardefs[root].owner_spec == Some(current)
        {
            return;
        }
        let arrtype = self.shrunk_type(root, bound);
        let mut errors: Vec<(String, String)> = Vec::new();
        let mut held_items = Vec::new();
        self.held_operands(|_tc, h| held_items.push(h.clone()));

        let ctx = LiveViewCtx {
            at,
            prefix,
            root,
            what,
            growonly,
            bound,
            current,
            arrtype,
        };

        for h in held_items {
            let Some(v_ty) = h.v.ty else { continue };
            let mut vs = self.live_views(LiveViewsQuery {
                p: &h.v.prov,
                t: v_ty,
                slotonly: h.location || h.reread,
                isvar: false,
                inplace: h.inplace,
                base: None,
                growonly,
                arrtype,
            });
            vs.retain(|w| {
                w.p.roots
                    .any(|a| self.view_judges(w, a, root, growonly, arrtype))
            });
            if vs.is_empty() {
                continue;
            }
            let mut name = self.expr_str(h.node);
            if name.contains('\n') {
                name = if h.loop_node.is_some() {
                    "a for loop's sequence".to_string()
                } else {
                    "an earlier expression value".to_string()
                };
            }
            for w in vs {
                self.record_live_view(&ctx, &w, &name, &mut errors);
            }
        }

        let mut vars_to_scan = Vec::new();
        self.shrink_scan_vars(|tc, v| {
            if v != root && tc.ast.vardefs[v].ty.is_some() {
                vars_to_scan.push(v);
            }
        });

        for v in vars_to_scan {
            let saved_paths_live = self.pathslive;
            if self.rebuilding && self.exposed_later(v) {
                self.pathslive = true;
            }
            let t = self.ast.vardefs[v].ty.unwrap();
            let mut vs = Vec::new();
            if is_ref_or_slice(&self.ast.types[t]) && self.ast.vardefs[v].component_owner.is_none()
            {
                if self.ast.vardefs[v].ref_root_known {
                    let ref_prov = self.ast.vardefs[v].ref_prov.clone();
                    vs = self.live_views(LiveViewsQuery {
                        p: &ref_prov,
                        t,
                        slotonly: false,
                        isvar: self.ast.vardefs[v].is_var,
                        inplace: false,
                        base: Some(v),
                        growonly,
                        arrtype,
                    });
                }
            } else if growonly && self.holds_plain_ref(t) {
                let mut seen = HashSet::new();
                let mut from = self.live_event_base(v);
                let mut since = 0;
                let loaded = self.load_type(t);
                if !self.pathslive && self.killed_for(v, Some(v), loaded, arrtype, &mut since) {
                    from = from.max(since);
                }
                self.recorded_views(v, from, t, &mut vs, &mut seen);
            }
            vs.retain(|w| {
                w.p.roots
                    .any(|a| self.view_judges(w, a, root, growonly, arrtype))
            });
            if vs.is_empty() || !self.used_after(v) {
                self.pathslive = saved_paths_live;
                continue;
            }
            let vname = self.ast.vardefs[v].name.clone();
            for w in vs {
                self.record_live_view(&ctx, &w, &vname, &mut errors);
            }
            self.pathslive = saved_paths_live;
        }

        if let Some((_name, msg)) = errors.into_iter().next() {
            self.error(at, msg);
        }
    }

    fn record_live_view(
        &mut self,
        ctx: &LiveViewCtx<'_>,
        w: &LiveView,
        name: &str,
        errors: &mut Vec<(String, String)>,
    ) {
        for a in &w.p.roots.alts {
            if !self.view_judges(w, a, ctx.root, ctx.growonly, ctx.arrtype) {
                continue;
            }
            let frame = self
                .frames
                .iter()
                .rposition(|f| f.spec == Some(ctx.current));
            // An instance's storage, which only its row reaches.
            let rd = &self.ast.vardefs[ctx.root];
            let instance = (rd.is_global && rd.name.starts_with("__i"))
                || self
                    .ast
                    .surface
                    .local_display
                    .contains_key(&(rd.line, rd.name.clone()));
            let by_param = instance
                && a.root
                    .zip(frame)
                    .is_some_and(|(r, fi)| self.param_beside_in(r, ctx.root, fi));
            let ls = LiveShrink {
                shrunk: Some(ctx.root),
                shrunk_exact: ctx.bound.is_none(),
                bound: ctx.bound,
                live: a.root,
                live_exact: a.exact,
                live_projected: a.projected,
                pointee: w.pointee,
                byte_view: w.p.byte_view,
                grow_only: ctx.growonly,
                name: if by_param {
                    self.param_named(ctx.current, a.root)
                        .unwrap_or_else(|| name.to_string())
                } else {
                    name.to_string()
                },
                contents: w.contents,
                in_place: w.inplace,
                by_param,
            };
            // What the caller stored behind an excl parameter, read back
            // with the caller's precision, is the callee's to judge (§5.1
            // rule 4, §9.5, §9.6).
            if w.contents
                && a.root == Some(ctx.root)
                && let Some(holder) = self.caller_stored_holder(ctx.current, ctx.root, ctx.what)
            {
                // As the shrink writes its target: `t.r.clear()`, `s.path = ..`.
                let written = match &self.ast.nodes[ctx.at].kind {
                    NodeKind::Call { callee, .. } => match &self.ast.nodes[*callee].kind {
                        NodeKind::Dot { obj, .. } => Some(self.expr_str(*obj)),
                        _ => None,
                    },
                    NodeKind::Assign { lhs, .. } => Some(self.expr_str(*lhs)),
                    _ => None,
                }
                .unwrap_or_else(|| ctx.what.to_string());
                let prefix = ctx
                    .prefix
                    .strip_suffix(ctx.what)
                    .map_or(ctx.prefix.to_string(), |p| format!("{p}{written}"));
                errors.push((
                    holder.clone(),
                    format!("{prefix} while {holder} is still used: what it holds may refer into {written} (§5.1)"),
                ));
                continue;
            }
            if !self.note_live_shrink(ls, ctx.current) {
                let section = if ctx.growonly { " (§5.1)" } else { " (§5.2)" };
                errors.push((
                    name.to_string(),
                    format!(
                        "{}{section}",
                        super::shrink_msg::shrink_conflict(ctx.prefix, name, ctx.what)
                    ),
                ));
            }
        }
    }

    fn view_judges(
        &mut self,
        w: &LiveView,
        a: &RootAlt,
        root: VarDefId,
        growonly: bool,
        arrtype: Option<TypeId>,
    ) -> bool {
        if growonly
            && !self.pathslive
            && w.contents
            && !w.inplace
            && w.pointee.is_some()
            && arrtype.is_some()
            && !self.can_hold_view_into(w.pointee.unwrap(), arrtype)
        {
            return false;
        }
        (w.contents || self.callers_judge(a.root, root))
            && (growonly || w.reached || w.inplace || !a.slotread)
    }

    fn live_views(&mut self, q: LiveViewsQuery<'_>) -> Vec<LiveView> {
        let mut out = Vec::new();
        let is_ref = matches!(self.ast.types[q.t].kind, TypeKind::Ref { .. });
        let ref_sub_resizable = if let TypeKind::Ref { sub, .. } = self.ast.types[q.t].kind {
            self.class_of(sub) == SizeClass::Resizable
        } else {
            false
        };

        if q.inplace || !is_ref || !ref_sub_resizable {
            let mut own = q.p.clone();
            if (q.growonly || q.inplace) && !q.isvar {
                let mut held = q.p.clone();
                held.roots.alts.retain(|a| a.classread);
                own.roots.alts.retain(|a| !a.classread);
                let first = out.len();
                self.held_views(
                    HeldViewsQuery {
                        p: &held,
                        held: q.t,
                        isvar: false,
                        temps: None,
                        base: None,
                        arrtype: None,
                    },
                    &mut out,
                );
                for item in &mut out[first..] {
                    item.inplace = q.inplace;
                }
            }
            out.push(LiveView {
                p: own,
                pointee: Some(self.pointee_of(q.t)),
                reached: false,
                contents: false,
                inplace: q.inplace,
            });
        }
        if q.slotonly || q.inplace {
            return out;
        }

        if let TypeKind::Slice { sub } = self.ast.types[q.t].kind {
            if q.growonly && self.holds_plain_ref(sub) {
                self.held_views(
                    HeldViewsQuery {
                        p: q.p,
                        held: sub,
                        isvar: q.isvar,
                        temps: None,
                        base: None,
                        arrtype: None,
                    },
                    &mut out,
                );
            }
            return out;
        }
        let TypeKind::Ref { sub, .. } = self.ast.types[q.t].kind else {
            return out;
        };
        let r = q.p.roots.root(&self.ast.vardefs);
        if matches!(self.ast.types[sub].kind, TypeKind::Slice { .. }) {
            let TypeKind::Slice { sub: slice_sub } = self.ast.types[sub].kind else {
                unreachable!()
            };
            let sv = if let Some(r_id) = r
                && q.p.roots.exact()
                && self.ast.vardefs[r_id]
                    .ty
                    .is_some_and(|rt| is_ref_or_slice(&self.ast.types[rt]))
            {
                let mut r_ref = self.ast.vardefs[r_id].ref_prov.clone();
                if !self.ast.vardefs[r_id].ref_root_known {
                    if self.unbound_is_bottom() {
                        r_ref.roots.clear();
                    } else {
                        r_ref.roots.set(Some(self.temproot), false, None, false);
                    }
                }
                r_ref
            } else {
                self.slot_view(q.p, sub)
            };
            out.push(LiveView {
                p: sv.clone(),
                pointee: Some(slice_sub),
                reached: true,
                contents: false,
                inplace: false,
            });
            if q.growonly && self.holds_plain_ref(slice_sub) {
                self.held_views(
                    HeldViewsQuery {
                        p: &sv,
                        held: slice_sub,
                        isvar: q.isvar,
                        temps: None,
                        base: None,
                        arrtype: None,
                    },
                    &mut out,
                );
            }
        } else if q.growonly && self.holds_plain_ref(sub) {
            self.held_views(
                HeldViewsQuery {
                    p: q.p,
                    held: sub,
                    isvar: q.isvar,
                    temps: None,
                    base: q.base,
                    arrtype: q.arrtype,
                },
                &mut out,
            );
        }
        out
    }

    pub fn recorded_views(
        &mut self,
        h: VarDefId,
        from: usize,
        ht: TypeId,
        out: &mut Vec<LiveView>,
        seen: &mut HashSet<VarDefId>,
    ) {
        if !seen.insert(h) {
            return;
        }
        self.each_holder_event(h, from, &mut |tc, e| {
            if e.class_read {
                let mut cv = Prov::default();
                cv.roots.set(e.src, true, None, false);
                let src_byteview = e.src.is_some_and(|s| tc.ast.vardefs[s].content_byte_view);
                cv.byte_view = e.byte_view || src_byteview;
                out.push(LiveView {
                    p: cv,
                    pointee: Some(ht),
                    reached: true,
                    contents: true,
                    inplace: false,
                });
                return;
            }
            tc.stored_views(
                StoredViewEvent {
                    r: e.root,
                    exact: e.exact,
                    pointee: e.pointee,
                    sliceref: e.slice_ref,
                    byteview: e.byte_view,
                    ht,
                },
                out,
                seen,
            );
        });
    }

    pub fn stored_views(
        &mut self,
        ev: StoredViewEvent,
        out: &mut Vec<LiveView>,
        seen: &mut HashSet<VarDefId>,
    ) {
        let mut ep = Prov::default();
        ep.roots.set(ev.r, ev.exact, None, false);
        ep.byte_view = ev.byteview;
        out.push(LiveView {
            p: ep,
            pointee: ev.pointee,
            reached: true,
            contents: false,
            inplace: false,
        });
        let Some(r_id) = ev.r else { return };
        if self.ast.vardefs[r_id].is_global {
            return;
        }
        let mut slots = Vec::new();
        if let Some(pt) = ev.pointee {
            slots.push((pt, ev.sliceref));
        } else {
            self.ref_slots(ev.ht, &mut slots);
        }
        for (st, slice) in slots {
            if !self.holds_plain_ref(st) {
                continue;
            }
            if ev.exact
                && self.ast.vardefs[r_id]
                    .ty
                    .is_some_and(|rt| !is_ref_or_slice(&self.ast.types[rt]))
            {
                let rt = self.ast.vardefs[r_id].ty.unwrap();
                self.recorded_views(r_id, 0, rt, out, seen);
                return;
            }
            if ev.exact && self.is_class_root(Some(r_id)) && !slice {
                self.recorded_views(r_id, 0, st, out, seen);
                let mut cv = Prov::default();
                cv.roots.set(Some(r_id), true, None, false);
                cv.byte_view = ev.byteview || self.ast.vardefs[r_id].content_byte_view;
                out.push(LiveView {
                    p: cv,
                    pointee: Some(st),
                    reached: true,
                    contents: true,
                    inplace: false,
                });
                continue;
            }
            let mut bv = Prov::default();
            bv.roots.set(Some(r_id), false, None, false);
            bv.byte_view = self.ast.vardefs[r_id].content_byte_view
                || (self.ast.vardefs[r_id].ty.is_some_and(|rt| {
                    is_ref_or_slice(&self.ast.types[rt])
                        && self.ast.vardefs[r_id].ref_prov.byte_view
                }));
            let mut ps = Vec::new();
            self.reached_through_refs(st, &mut ps);
            for pt in ps {
                out.push(LiveView {
                    p: bv.clone(),
                    pointee: Some(pt),
                    reached: true,
                    contents: false,
                    inplace: false,
                });
            }
        }
    }

    pub fn held_views(&mut self, q: HeldViewsQuery<'_>, out: &mut Vec<LiveView>) {
        let mut pointees = Vec::new();
        self.reached_through_refs(q.held, &mut pointees);

        for a in &q.p.roots.alts {
            let Some(r) = a.root else { continue };
            if self.ast.vardefs[r].is_global {
                continue;
            }
            let mut seen = HashSet::new();
            let mut since = 0;
            let emptied = q.base.is_some()
                && a.exact
                && !q.isvar
                && !self.pathslive
                && self.killed_for(r, q.base, q.held, q.arrtype, &mut since);
            let from = if emptied {
                self.live_event_base(r).max(since)
            } else {
                self.live_event_base(r)
            };

            if a.exact
                && self.ast.vardefs[r]
                    .ty
                    .is_some_and(|rt| !is_ref_or_slice(&self.ast.types[rt]))
                && !q.isvar
            {
                let rt = self.ast.vardefs[r].ty.unwrap();
                self.recorded_views(r, from, rt, out, &mut seen);
                continue;
            }

            if (a.exact || a.classread) && self.is_class_root(Some(r)) && !q.isvar {
                self.recorded_views(r, from, q.held, out, &mut seen);
                if emptied {
                    continue;
                }
                let mut cv = Prov::default();
                cv.roots.set(Some(r), true, None, false);
                cv.byte_view = q.p.byte_view || self.ast.vardefs[r].content_byte_view;
                out.push(LiveView {
                    p: cv,
                    pointee: Some(q.held),
                    reached: true,
                    contents: true,
                    inplace: false,
                });
                continue;
            }

            let mut made: Option<&Roots> = None;
            if let Some(tmps) = q.temps
                && self.is_temp(Some(r))
            {
                for (t, c) in tmps {
                    if *t == r {
                        made = Some(c);
                        break;
                    }
                }
            }

            if let Some(made_roots) = made {
                for c in &made_roots.alts {
                    if c.root.is_some() {
                        self.stored_views(
                            StoredViewEvent {
                                r: c.root,
                                exact: c.exact,
                                pointee: None,
                                sliceref: false,
                                byteview: q.p.byte_view,
                                ht: q.held,
                            },
                            out,
                            &mut seen,
                        );
                    }
                }
                continue;
            }

            let mut hv = Prov::default();
            hv.roots.set(Some(r), false, None, false);
            hv.byte_view = q.p.byte_view || self.ast.vardefs[r].content_byte_view;
            for pt in &pointees {
                out.push(LiveView {
                    p: hv.clone(),
                    pointee: Some(*pt),
                    reached: true,
                    contents: false,
                    inplace: false,
                });
            }
        }
    }

    pub fn each_holder_event<F: FnMut(&mut Self, &StoreEvent)>(
        &mut self,
        holder: VarDefId,
        from: usize,
        f: &mut F,
    ) {
        let mut seen = HashSet::new();
        self.walk_holder_root(holder, from, &mut seen, f);
    }

    fn walk_holder_root<F: FnMut(&mut Self, &StoreEvent)>(
        &mut self,
        h: VarDefId,
        start: usize,
        seen: &mut HashSet<VarDefId>,
        f: &mut F,
    ) {
        if !seen.insert(h) {
            return;
        }
        if let Some(ty) = self.ast.vardefs[h].ty
            && self.class_of(ty) == SizeClass::Root
        {
            for c in self.ast.vardefs[h].components.clone() {
                self.walk_holder_root(c, start, seen, f);
            }
        }
        let n_events = self.storeevents.len();
        for i in start..n_events {
            let e = self.storeevents[i].clone();
            if e.container != Some(h) || self.stored_later(i) {
                continue;
            }
            if let Some(src) = e.src {
                let is_global = self.ast.vardefs[src].is_global;
                let has_type = self.ast.vardefs[src].ty.is_some();
                if !is_global && has_type {
                    self.walk_holder_root(src, 0, seen, f);
                    continue;
                }
            }
            if e.class_read {
                if let Some(src) = e.src {
                    self.walk_holder_root(src, 0, seen, f);
                }
                f(self, &e);
                continue;
            }
            let mut e_mod = e;
            if let Some(src) = e_mod.src {
                e_mod.root = Some(src);
                e_mod.exact = false;
                if self.ast.vardefs[src].is_global {
                    e_mod.pointee = None;
                }
            }
            if e_mod.root.is_some() {
                f(self, &e_mod);
            }
        }
    }

    pub fn each_holder_root<F: FnMut(&mut Self, Option<VarDefId>, bool, bool, bool)>(
        &mut self,
        holder: VarDefId,
        from: usize,
        f: &mut F,
    ) {
        self.each_holder_event(holder, from, &mut |tc, e| {
            f(tc, e.root, e.exact, e.slice_ref, e.byte_view);
        });
    }

    /// The parameter of `spec` that is `r`, or whose storage `r` is.
    fn param_named(&self, spec: FnSpecId, r: Option<VarDefId>) -> Option<String> {
        let r = r?;
        let params = &self.ast.fnspecs[spec].params;
        params
            .iter()
            .find(|&&p| p == r || self.ref_root_of(p) == Some(r))
            .map(|&p| self.ast.vardefs[p].name.clone())
    }
}
