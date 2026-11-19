use std::collections::HashSet;

use super::state::*;
use crate::ast::*;

impl<'a> TypeCheck<'a> {
    pub fn note_lit_elem(&mut self, deep: &mut LitDeep, at: NodeId, v: &Val, t: Option<TypeId>) {
        let Some(t) = t else {
            return;
        };
        let isrs = self.ast.types[t].is_ref_or_slice();
        if !isrs && !self.holds_plain_ref(t) {
            return;
        }
        if v.isnull {
            return;
        }
        let roots = if isrs {
            v.prov.roots.clone()
        } else {
            self.contents_of(v)
        };
        let mut reach = false;
        if let Some(gs) = self.stored_into_grow_shrink(v, &roots, t, !isrs, &mut reach) {
            let wording = Self::may_point_wording(&roots, gs);
            let err = self.never_stored_error(gs, wording, reach);
            self.error(at, err);
        }
        deep.roots.add_roots(&roots);
        deep.byteview = deep.byteview || v.byte_view;
    }

    pub fn holder_from_lit(&mut self, v: &mut Val, deep: &LitDeep) {
        let Some(vt) = v.ty else {
            return;
        };
        if !self.holds_plain_ref(vt) {
            return;
        }
        v.holderset = true;
        v.contents = deep.roots.clone();
        v.byte_view = deep.byteview;
    }

    pub fn push_store_event(&mut self, e: StoreEvent) {
        let idx = self.storeevents.len();
        if e.container.is_some() {
            for k in &mut self.cur.kills {
                if k.container != e.container {
                    continue;
                }
                let d = match &self.holder_flow.store_path {
                    Some((b, p)) if k.base == Some(*b) => p.clone(),
                    _ => "*".to_string(),
                };
                k.dirty = Some(match k.dirty.take() {
                    Some(x) if x != d => "*".to_string(),
                    _ => d,
                });
            }
        }
        if let Some(c) = e.container {
            self.stores_by_container.entry(c).or_default().push(idx);
        }
        self.storeevents.push(e);
    }

    pub fn add_store_event(&mut self, e: StoreEvent) {
        let at = self.storeevents.len();
        self.push_store_event(e.clone());
        self.madestores.push(e.clone());
        self.note_slot_store(&e);
        let Some(container) = e.container else {
            return;
        };
        if self.ast.vardefs[container].ty.is_some() || self.ast.vardefs[container].is_global {
            return;
        }
        let Some(spec) = self.cur_real_frame().spec else {
            return;
        };
        let origin = |tc: &mut Self, m: usize| {
            if tc.replay.classorigins.is_none() || m < tc.replay.classbase {
                return;
            }
            let k = m - tc.replay.classbase;
            let os = tc.replay.classorigins.as_mut().unwrap();
            if k >= os.len() {
                os.resize(k + 1, tc.replay.origin);
                return;
            }
            os[k] = if os[k] < 0 || tc.replay.origin < 0 {
                -1
            } else {
                os[k].min(tc.replay.origin)
            };
        };
        let mut found = None;
        let events = self.ast.fnspecs[spec].record.class_events.clone();
        for (m, o) in events.iter().enumerate() {
            if o.container == e.container
                && o.root == e.root
                && o.src == e.src
                && o.exact == e.exact
                && o.byte_view == e.byte_view
                && o.bound == e.bound
                && o.slot == e.slot
                && o.slice_ref == e.slice_ref
                && o.pointee.is_some() == e.pointee.is_some()
                && (o.pointee.is_none() || self.type_eq(o.pointee.unwrap(), e.pointee.unwrap()))
                && o.reached.is_some() == e.reached.is_some()
                && (o.reached.is_none() || self.type_eq(o.reached.unwrap(), e.reached.unwrap()))
            {
                let entry = &mut self.ast.fnspecs[spec].record.class_events[m];
                entry.class_read = entry.class_read && e.class_read;
                found = Some(m);
                break;
            }
        }
        let m = found.unwrap_or_else(|| {
            self.ast.fnspecs[spec].record.class_events.push(e);
            self.ast.fnspecs[spec].record.class_events.len() - 1
        });
        origin(self, m);
        self.holder_flow
            .class_hits
            .entry((spec, m))
            .or_default()
            .push(at);
    }

    pub fn note_slot_store(&mut self, e: &StoreEvent) {
        let Some(x) = e.container else {
            return;
        };
        if self.ast.vardefs[x].ty.is_some()
            || self.ast.vardefs[x].is_global
            || self.is_temp(Some(x))
        {
            return;
        }
        let own = self.cur_real_frame().spec;
        let mut seen = HashSet::new();
        let real_idx = self.real_frame_index();
        for fi in (real_idx..self.frames.len()).rev() {
            let mut s = self.frames[fi].lexspec;
            while let Some(spec) = s {
                if !seen.insert(spec) {
                    break;
                }
                let classroots = self.ast.fnspecs[spec].class_roots.clone();
                for slot in classroots {
                    if slot == usize::MAX {
                        continue;
                    }
                    if let Some(hh) = self.ast.vardefs[slot].held_holder {
                        let mut a = RootAlt {
                            root: e.root,
                            exact: e.exact,
                            ..Default::default()
                        };
                        if self.ast.vardefs[hh].owner_spec != own {
                            a = RootAlt {
                                root: Some(slot),
                                exact: false,
                                classread: true,
                                ..Default::default()
                            };
                        }
                        self.add_contents(hh, &a, e.class_read, e.src);
                        if e.byte_view && !self.ast.vardefs[hh].content_byte_view {
                            self.ast.vardefs[hh].content_byte_view = true;
                            self.note_fact(hh, 0);
                        }
                    }
                    if let Some(h) = self.ast.vardefs[slot].held_slice {
                        let h_sub = self.ast.vardefs[h]
                            .ty
                            .and_then(|t| self.ast.types[t].slice_sub());
                        if x != slot
                            && ((e.pointee.is_some()
                                && !self.top_const_eq(e.pointee.unwrap(), h_sub.unwrap()))
                                || (e.reached.is_some()
                                    && !self.can_contain(
                                        e.reached.unwrap(),
                                        self.ast.vardefs[h].ty.unwrap(),
                                    )))
                        {
                            continue;
                        }
                        let mut a = RootAlt {
                            root: e.root,
                            exact: e.exact,
                            ..Default::default()
                        };
                        if self.ast.vardefs[h].owner_spec != own {
                            a = RootAlt {
                                root: Some(slot),
                                exact: false,
                                ..Default::default()
                            };
                        }
                        let mut changed = self.ast.vardefs[h].ref_prov.roots.add_alt(a);
                        if e.byte_view && !self.ast.vardefs[h].ref_prov.byte_view {
                            self.ast.vardefs[h].ref_prov.byte_view = true;
                            changed = true;
                        }
                        if changed {
                            self.note_fact(h, 0);
                        }
                    }
                }
                s = self.ast.fnspecs[spec].lex_parent;
            }
        }
    }
}
