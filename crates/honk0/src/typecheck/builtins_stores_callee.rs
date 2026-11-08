use super::state::*;
use crate::ast::*;

impl<'a> TypeCheck<'a> {
    pub fn apply_callee_stores(
        &mut self,
        spec: FnSpecId,
        argvals: &[Val],
        at: NodeId,
        mut origins: Option<&mut Vec<isize>>,
    ) {
        let base = self.storeevents.len();
        let tag = |tc: &Self, origins: &mut Option<&mut Vec<isize>>, from: usize, origin: isize| {
            let Some(os) = origins.as_deref_mut() else {
                return;
            };
            let cur_len = tc.storeevents.len();
            if cur_len >= base {
                let need = cur_len - base;
                if os.len() < need {
                    os.resize(need, -1);
                }
                for i in from.max(base)..cur_len {
                    os[i - base] = origin;
                }
            }
        };

        let classat = |tc: &mut Self, cr: Option<VarDefId>, out: &mut Roots| -> isize {
            let Some(cr_id) = cr else {
                return -1;
            };
            let mut view = false;
            let p = tc.class_param(spec, cr_id, &mut view);
            if p >= 0 && (p as usize) < argvals.len() {
                *out = tc.map_class(spec, cr_id, argvals);
            }
            p
        };

        let paramof = |tc: &Self, cr: Option<VarDefId>| -> isize {
            let Some(cr_id) = cr else {
                return -1;
            };
            for (p, &p_vd) in tc.ast.fnspecs[spec].params.iter().enumerate() {
                if p >= argvals.len() {
                    break;
                }
                if tc.ast.vardefs[p_vd].ref_prov.roots.root(&tc.ast.vardefs) == Some(cr_id) {
                    return p as isize;
                }
            }
            -1
        };

        let mapped = |tc: &mut Self, cr: Option<VarDefId>, exact: bool| -> Roots {
            let mut r = Roots::default();
            if classat(tc, cr, &mut r) < 0 {
                r.set(cr, exact, None, false);
                return r;
            }
            if exact { r } else { Self::bounds(&r) }
        };

        let source = |tc: &mut Self, src: Option<VarDefId>| -> Option<VarDefId> {
            let mut r = Roots::default();
            if classat(tc, src, &mut r) < 0 {
                return src;
            }
            if r.exact() {
                tc.store_source(r.alts[0].root)
            } else {
                None
            }
        };

        self.note_class_uses(spec, argvals);
        let Some(rec) = self.record_of(spec) else {
            return;
        };
        let (event_start, event_end) = (rec.event_start, rec.event_end);
        let classevents = rec.class_events.clone();

        let lexical_container = |tc: &mut Self, x: VarDefId| -> bool {
            let mut named = false;
            let last_frame = tc.frames.len() as isize - 1;
            let cur_spec = tc.cur_real_frame().spec;
            tc.each_named_var(last_frame, cur_spec, |tc_inner, i| {
                if tc_inner.vars[i] == x {
                    named = true;
                }
            });
            named
        };

        if !self.ast.fnspecs[spec].in_progress && self.ast.fnspecs[spec].class_roots.len() > 1 {
            let ofcallee = |tc: &mut Self, a: &RootAlt| -> bool {
                let mut unused = Roots::default();
                classat(tc, a.root, &mut unused) >= 0
            };
            let last_frame = self.frames.len() as isize - 1;
            let cur_spec = self.cur_real_frame().spec;
            let mut modified_vars = Vec::new();
            self.each_named_var(last_frame, cur_spec, |tc, i| {
                let x = tc.vars[i];
                if let Some(xt) = tc.ast.vardefs[x].ty
                    && tc.ast.types[xt].is_ref_or_slice()
                    && !tc.ast.vardefs[x].is_global
                {
                    let has = tc.ast.vardefs[x]
                        .ref_prov
                        .roots
                        .alts
                        .clone()
                        .iter()
                        .any(|a| ofcallee(tc, a));
                    if has {
                        modified_vars.push(x);
                    }
                }
            });
            for x in modified_vars {
                self.ast.fnspecs[spec].stores_out = true;
                let mut bound = Roots::default();
                let alts = self.ast.vardefs[x].ref_prov.roots.alts.clone();
                let mut kept = Vec::new();
                for a in &alts {
                    if ofcallee(self, a) {
                        let xt = self.ast.vardefs[x].ty.unwrap();
                        let m = self.ret_alt_val(spec, a, argvals, xt, at);
                        bound.add_roots(&m.prov.roots);
                    } else {
                        kept.push(*a);
                    }
                }
                self.ast.vardefs[x].ref_prov.roots.alts = kept;
                self.add_binding(x, &bound);
            }
        }

        let end = event_end.min(self.storeevents.len());
        for i in event_start..end {
            let mut e = self.storeevents[i].clone();
            if self.ast.fnspecs[spec].in_progress
                && e.container
                    .is_some_and(|c| self.ast.vardefs[c].owner_spec == Some(spec))
            {
                continue;
            }
            let r = mapped(self, e.root, e.exact);
            let src = source(self, e.src);
            e.class_read = e.class_read && self.is_class_root(src);
            let x = e.container;
            let mut own = Roots::default();
            if !self.ast.fnspecs[spec].in_progress
                && classat(self, e.root, &mut own) >= 0
                && let Some(x_id) = x
                && let Some(xt) = self.ast.vardefs[x_id].ty
                && !self.ast.types[xt].is_ref_or_slice()
                && !self.ast.vardefs[x_id].is_global
                && !self.is_temp(Some(x_id))
                && lexical_container(self, x_id)
            {
                self.ast.fnspecs[spec].stores_out = true;
                self.ast.vardefs[x_id]
                    .contents
                    .alts
                    .retain(|c| c.root != e.root);
                for a in &r.alts {
                    self.add_contents(x_id, a, e.class_read, src);
                }
            }
            for (k, a) in r.alts.iter().enumerate() {
                e.root = a.root;
                e.exact = a.exact;
                e.src = src;
                if k == 0 {
                    self.storeevents[i] = e.clone();
                } else {
                    self.push_store_event(e.clone());
                }
            }
        }

        let slotval = |tc: &mut Self, e: &StoreEvent| -> Val {
            let mut v = Val {
                ty: e.reached,
                prov: Prov {
                    byte_view: e.byte_view,
                    ..Default::default()
                },
                ..Default::default()
            };
            let q = paramof(tc, e.root);
            let qt = if q >= 0 {
                Some(tc.ast.fnspecs[spec].arg_types[q as usize])
            } else {
                None
            };
            if let Some(q_ty) = qt
                && matches!(tc.ast.types[q_ty].kind, TypeKind::Ref { .. })
                && matches!(
                    tc.ast.types[tc.ast.types[q_ty].ref_sub().unwrap()].kind,
                    TypeKind::Slice { .. }
                )
                && !e.exact
            {
                let elem_t = tc.ast.types[tc.ast.types[q_ty].ref_sub().unwrap()]
                    .slice_sub()
                    .unwrap();
                if !tc.ast.types[elem_t].is_ref_or_slice() && !tc.holds_plain_ref(elem_t) {
                    let held =
                        tc.slot_view(&argvals[q as usize], tc.ast.types[q_ty].ref_sub().unwrap());
                    v.prov.roots.take_alts(&held.roots);
                    v.byte_view = v.byte_view || held.byte_view;
                    v.fresh_view = held.fresh_view;
                    return v;
                }
            }
            v.prov.roots.take_alts(&mapped(tc, e.root, e.exact));
            v
        };

        struct SlotStore {
            root: Option<VarDefId>,
            bound: bool,
            e: StoreEvent,
            via: String,
        }
        let mut slotstores: Vec<SlotStore> = Vec::new();

        let mappedheld = |tc: &mut Self, cr: Option<VarDefId>| -> Roots {
            let mut r = Roots::default();
            classat(tc, cr, &mut r);
            let mut out = Roots {
                unknown: r.unknown,
                ..Default::default()
            };
            for a in &r.alts {
                let mut one = Roots::default();
                one.alts.push(*a);
                if a.exact && tc.is_class_root(a.root) {
                    out.add_alt(RootAlt {
                        root: a.root,
                        exact: false,
                        from: None,
                        slotread: a.slotread,
                        classread: true,
                        projected: false,
                    });
                    continue;
                }
                let added = if a.exact {
                    tc.held_at(&one, false)
                } else {
                    Self::bounds(&one)
                };
                out.add_roots(&added);
            }
            out
        };

        #[derive(PartialEq, Eq)]
        struct Made {
            e_idx: usize,
            target: Option<VarDefId>,
            root: Option<VarDefId>,
        }
        let mut made: Vec<Made> = Vec::new();

        let push = |tc: &mut Self,
                    container: Option<VarDefId>,
                    a: &RootAlt,
                    pointee: Option<TypeId>,
                    src: Option<VarDefId>,
                    classread: bool,
                    byteview: bool,
                    reached: Option<TypeId>,
                    bound: bool,
                    slot: bool,
                    sliceref: bool| {
            let mut eff_src = src;
            let mut eff_classread = classread;
            if eff_src.is_none() && !a.exact && a.classread && tc.is_class_root(a.root) {
                eff_src = a.root;
                eff_classread = true;
            }
            let Some(c_id) = container else {
                return;
            };
            if eff_src == Some(c_id) && !bound {
                return;
            }
            let at_line = tc.ast.nodes[at].line;
            let e = StoreEvent {
                container: Some(c_id),
                root: a.root,
                src: eff_src,
                exact: a.exact,
                pointee: if byteview { None } else { pointee },
                byte_view: byteview,
                at: at_line,
                reached,
                bound,
                slot,
                slice_ref: sliceref,
                class_read: eff_classread,
            };
            tc.ast.vardefs[c_id].content_byte_view |= byteview;
            if let Some(ct) = tc.ast.vardefs[c_id].ty
                && (!tc.ast.types[ct].is_ref_or_slice()
                    || tc.ast.vardefs[c_id].component_owner.is_some())
            {
                tc.add_contents(c_id, a, eff_classread, eff_src);
            }
            tc.add_store_event(e);
        };

        let applyevent = |tc: &mut Self,
                          e_idx: usize,
                          e: &StoreEvent,
                          mappedroots: &Roots,
                          first: bool,
                          slotstores: &mut Vec<SlotStore>,
                          made: &mut Vec<Made>| {
            let mut r = mappedroots.clone();
            if let Some(pt) = e.pointee
                && !e.byte_view
            {
                r.alts.retain(|a| {
                    if a.exact
                        && let Some(root_id) = a.root
                        && let Some(rt) = tc.ast.vardefs[root_id].ty
                    {
                        let loaded = tc.load_type(rt);
                        tc.may_hold_value_of(loaded, pt)
                    } else {
                        true
                    }
                });
            }
            let mut cr = Roots::default();
            let p = classat(tc, e.container, &mut cr);
            let src = source(tc, e.src);
            let classread = e.class_read && tc.is_class_root(src);
            if p < 0 {
                if let Some(c_id) = e.container
                    && tc.ast.vardefs[c_id].ty.is_some()
                    && !tc.ast.vardefs[c_id].is_global
                    && !lexical_container(tc, c_id)
                {
                    return;
                }
                for a in &r.alts {
                    let entry = Made {
                        e_idx,
                        target: e.container,
                        root: a.root,
                    };
                    if !made.contains(&entry) {
                        made.push(entry);
                        push(
                            tc,
                            e.container,
                            a,
                            e.pointee,
                            src,
                            classread,
                            e.byte_view,
                            e.reached,
                            e.bound,
                            e.slot,
                            e.slice_ref,
                        );
                    }
                }
                return;
            }
            let widen = e.bound || !cr.exact();
            if e.bound {
                cr.weaken();
            }
            let pname = tc.ast.functions[tc.ast.fnspecs[spec].sf].params[p as usize]
                .name
                .clone();
            let targets = tc.shrink_targets(&cr, e.reached, e.slot, false);
            for t in targets {
                for a in &r.alts {
                    if widen && tc.depth(a.root) > tc.depth(t.root) {
                        let rname = a
                            .root
                            .map_or("static data", |r| tc.ast.vardefs[r].name.as_str());
                        let target_s = if let Some(tr) = t.root {
                            if t.bound {
                                format!(
                                    "storage of type {}",
                                    tc.type_str(tc.ast.vardefs[tr].ty.unwrap())
                                )
                            } else {
                                tc.ast.vardefs[tr].name.clone()
                            }
                        } else {
                            "static data".to_string()
                        };
                        let middle = if e.bound {
                            format!(" into what its parameter {pname} leads to, which may be ")
                        } else {
                            format!(
                                " through its parameter {pname}, whose argument may point into "
                            )
                        };
                        tc.error(at, format!("call {} stores a reference rooted at {rname}{middle}{target_s}, which {rname} does not outlive (§9.2)", tc.ast.functions[tc.ast.fnspecs[spec].sf].name));
                    }
                    let entry = Made {
                        e_idx,
                        target: t.root,
                        root: a.root,
                    };
                    if !made.contains(&entry) {
                        made.push(entry);
                        push(
                            tc,
                            t.root,
                            a,
                            e.pointee,
                            src,
                            classread,
                            e.byte_view,
                            e.reached,
                            t.bound,
                            e.slot,
                            e.slice_ref,
                        );
                    }
                }
                if e.slot && first {
                    let via_str = format!(
                        " through {}'s parameter {pname}{}",
                        tc.ast.functions[tc.ast.fnspecs[spec].sf].name,
                        if widen { ", which may name it" } else { "" }
                    );
                    slotstores.push(SlotStore {
                        root: t.root,
                        bound: t.bound,
                        e: e.clone(),
                        via: via_str,
                    });
                }
            }
        };

        let mut held: Vec<(usize, Roots)> = Vec::new();
        for (e_idx, e) in classevents.iter().enumerate() {
            if e.src == e.container && !e.bound {
                continue;
            }
            let mut unused = Roots::default();
            if e.class_read
                && e.src == e.root
                && !e.exact
                && classat(self, e.root, &mut unused) >= 0
            {
                held.push((e_idx, Roots::default()));
                continue;
            }
            let from = self.storeevents.len();
            self.replay.origin = e_idx as isize;
            let mr = mapped(self, e.root, e.exact);
            applyevent(self, e_idx, e, &mr, true, &mut slotstores, &mut made);
            self.replay.origin = -1;
            tag(self, &mut origins, from, e_idx as isize);
        }

        let mut again = !held.is_empty();
        let mut first = true;
        while again {
            again = false;
            for (e_idx, last) in &mut held {
                let e = &classevents[*e_idx];
                let r = mappedheld(self, e.root);
                if !first && r.same(last, CompareMode::All) {
                    continue;
                }
                *last = r.clone();
                again = true;
                let from = self.storeevents.len();
                self.replay.origin = *e_idx as isize;
                applyevent(self, *e_idx, e, &r, first, &mut slotstores, &mut made);
                self.replay.origin = -1;
                tag(self, &mut origins, from, *e_idx as isize);
            }
            first = false;
        }

        let mut slot_again = !slotstores.is_empty();
        while slot_again {
            slot_again = false;
            for ss in &slotstores {
                let sv = slotval(self, &ss.e);
                let changed =
                    self.store_into_slot(at, ss.root, ss.bound, ss.e.reached, &sv, &ss.via);
                slot_again = slot_again || changed;
            }
        }
        tag(self, &mut origins, self.storeevents.len(), -1);
    }
}
