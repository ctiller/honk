use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_spec_body_once(
        &mut self,
        spec: FnSpecId,
        mut argvals: Option<&mut Vec<Val>>,
        callline: Line,
        call: Option<NodeId>,
    ) {
        self.ast.fnspecs[spec].in_progress = true;
        let depth = self
            .frames
            .iter()
            .filter(|f| f.sf.is_some() && !f.isfunval)
            .count();
        if depth > 500 {
            self.error_line(callline, format!("compile-time call path too deep for the compiler's stack ({depth} nested calls)"));
        }
        let sf = self.ast.fnspecs[spec].sf;
        if self.ast.functions[sf].is_extern {
            self.check_extern_spec(spec);
            return;
        }
        self.ast.fnspecs[spec].record.event_start = self.storeevents.len();
        self.ast.fnspecs[spec].env_reads.clear();
        let oldparams = std::mem::take(&mut self.ast.fnspecs[spec].params);
        self.ast.fnspecs[spec].params.clear();
        self.enter_catch_frame(sf, true);
        let mut outernarrowed = Vec::new();
        let mut outerassigned = Vec::new();
        let mut exits = BodyExits::default();
        let lexframe = self.lex_frame_sf(self.ast.fnspecs[spec].lex_parent, sf);
        self.each_named_var(lexframe, Some(spec), |tc, i| {
            let v = tc.vars[i];
            outernarrowed.push((v, tc.ast.vardefs[v].narrowed));
            if tc.ast.vardefs[v].assigned {
                outerassigned.push((v, tc.ast.vardefs[v].maybe_assigned));
                return;
            }
            exits.vars.push(v);
            exits.maybeonentry.push(tc.ast.vardefs[v].maybe_assigned);
        });
        exits.assigned.resize(exits.vars.len(), false);
        exits.maybeassigned.resize(exits.vars.len(), false);
        for &g in &self.ast.globals {
            for &v in &self.ast.nodes[g].defs {
                outernarrowed.push((v, self.ast.vardefs[v].narrowed));
            }
        }
        let mut f = Frame::new();
        f.sf = Some(sf);
        f.spec = Some(spec);
        f.lexspec = Some(spec);
        f.lexframe = lexframe;
        if f.lexframe >= 0 {
            let parent = self.ast.fnspecs[spec].lex_parent;
            if let Some(&d) = self.declsiteof.get(&(parent, sf)) {
                f.decl = Some(d);
            }
        }
        f.scopebase = self.scopes.len();
        f.varbase = self.vars.len();
        f.callline = callline;
        f.expansiontrace = self.active_expansion_trace();
        f.argvals = argvals.as_deref().cloned();
        f.call = call;
        f.exits = Some(exits);
        self.frames.push(f);
        let fi = self.frames.len() - 1;
        self.outerbodies.push(std::mem::take(&mut self.cur));
        self.frames[fi].bodyidx = self.outerbodies.len();
        let savereach = self.reachable;
        let save_curdst = std::mem::take(&mut self.curdst);
        let save_callresultdsts = std::mem::take(&mut self.callresultdsts);
        let save_callresulttype = self.callresulttype.take();
        let save_constslot = self.constslot;
        self.constslot = false;
        let save_inreturn = self.inreturn;
        self.inreturn = false;
        self.reachable = true;
        self.push_scope(ScopeKind::Fn, None);

        let mut nclasses = 0;
        for ra in &self.ast.fnspecs[spec].roots {
            nclasses = nclasses.max(ra.cls);
        }
        for va in &self.ast.fnspecs[spec].views {
            nclasses = nclasses.max(va.cls);
        }
        let mut classroots = std::mem::take(&mut self.ast.fnspecs[spec].class_roots);
        if classroots.len() < (nclasses + 1) as usize {
            classroots.resize((nclasses + 1) as usize, usize::MAX);
        }
        let mut exactrefs = vec![true; classroots.len()];
        let params = self.ast.functions[sf].params.clone();
        for (i, p) in params.iter().enumerate() {
            let pt = self.ast.fnspecs[spec].arg_types[i];
            let sf_line = self.ast.functions[sf].line;
            self.validate_type(pt, sf_line, ValidPos::Param);
            let prev = if i < oldparams.len() {
                Some(oldparams[i])
            } else {
                None
            };
            let p_line = if p.line.line != 0 { p.line } else { sf_line };
            let vd = self.new_var(&p.name, Some(pt), p_line, p.is_var, prev);
            self.ast.vardefs[vd].is_param = true;
            self.ast.vardefs[vd].assigned = true;
            self.ast.vardefs[vd].maybe_assigned = true;
            if self.ast.fnspecs[spec].lit_params.contains(&i) {
                self.ast.vardefs[vd].r#unsized = true;
            }
            if self.ast.types[pt].is_ref_or_slice() {
                let ra = self.ast.fnspecs[spec].roots[i].clone();
                if ra.unknown {
                    self.ast.vardefs[vd].ref_prov.roots.set_unknown();
                } else if ra.cls == 0 {
                    self.ast.vardefs[vd]
                        .ref_prov
                        .roots
                        .set(None, true, None, false);
                } else {
                    let cls_idx = ra.cls as usize;
                    if classroots[cls_idx] == usize::MAX {
                        let rv = self.ast.new_var_def(p.name.clone(), Line::default());
                        self.ast.vardefs[rv].depth = ra.depth;
                        self.ast.vardefs[rv].class_from = argvals
                            .as_ref()
                            .and_then(|avs| avs[i].root(&self.ast.vardefs));
                        self.ast.vardefs[rv].pool_class = true;
                        self.ast.vardefs[rv].class_pools = ra.pools.clone();
                        self.ast.vardefs[rv].grow_shrink = ra.grow_shrink;
                        self.ast.vardefs[rv].gs_via = ra.gs_via;
                        self.ast.vardefs[rv].gs_elems = ra.gs_elems.clone();
                        self.ast.vardefs[rv].one_array = ra.one_array.clone();
                        classroots[cls_idx] = rv;
                    }
                    let cr = classroots[cls_idx];
                    let mut reach = self.ast.vardefs[cr].class_reach.clone();
                    self.reached_through_refs(pt, &mut reach);
                    self.ast.vardefs[cr].class_reach = reach;
                    self.ast.vardefs[cr]
                        .class_pools
                        .retain(|p| ra.pools.contains(p));
                    let is_ref = matches!(self.ast.types[pt].kind, TypeKind::Ref { .. });
                    let sub_ty = match &self.ast.types[pt].kind {
                        TypeKind::Ref { sub, .. } => Some(*sub),
                        _ => None,
                    };
                    let non_res = sub_ty.is_none_or(|st| {
                        self.class_of(st) != SizeClass::Resizable
                            && !(self.class_of(st) == SizeClass::Root && self.needs_cycle_stack(st))
                    });
                    if !is_ref || non_res || !ra.exact {
                        self.ast.vardefs[cr].pool_class = false;
                    }
                    if !ra.exact {
                        exactrefs[cls_idx] = false;
                    }
                    self.ast.vardefs[vd]
                        .ref_prov
                        .roots
                        .set(Some(cr), true, None, ra.slot_read);
                    self.ast.vardefs[cr].content_byte_view |= ra.byte_view;
                }
                self.ast.vardefs[vd].ref_root_known = true;
                self.ast.vardefs[vd].ref_prov.writable = ra.writable;
                self.ast.vardefs[vd].ref_prov.const_path = !ra.writable;
                self.ast.vardefs[vd].ref_prov.reusable = ra.reusable;
                self.ast.vardefs[vd].ref_prov.byte_view = ra.byte_view;
            } else if self.holds_plain_ref(pt) {
                let ra = self.ast.fnspecs[spec].roots[i].clone();
                if ra.unknown {
                    self.ast.vardefs[vd].ref_prov.roots.clear();
                    self.ast.vardefs[vd].ref_root_known = true;
                    self.ast.vardefs[vd].contents.set_unknown();
                    self.ast.fnspecs[spec].params.push(vd);
                    continue;
                }
                let mut cr = None;
                if ra.cls != 0 {
                    let cls_idx = ra.cls as usize;
                    if classroots[cls_idx] == usize::MAX {
                        let rv = self.ast.new_var_def(p.name.clone(), Line::default());
                        self.ast.vardefs[rv].depth = ra.depth;
                        self.ast.vardefs[rv].class_from = argvals
                            .as_mut()
                            .and_then(|avs| self.holder_root_of(&avs[i]));
                        self.ast.vardefs[rv].grow_shrink = ra.grow_shrink;
                        self.ast.vardefs[rv].gs_via = ra.gs_via;
                        self.ast.vardefs[rv].gs_elems = ra.gs_elems.clone();
                        self.ast.vardefs[rv].one_array = ra.one_array.clone();
                        classroots[cls_idx] = rv;
                    }
                    let cr_id = classroots[cls_idx];
                    self.ast.vardefs[cr_id].pool_class = false;
                    let mut reach = self.ast.vardefs[cr_id].class_reach.clone();
                    self.reached_through_refs(pt, &mut reach);
                    self.ast.vardefs[cr_id].class_reach = reach;
                    exactrefs[cls_idx] = false;
                    cr = Some(cr_id);
                }
                self.ast.vardefs[vd].content_byte_view = ra.byte_view;
                self.ast.vardefs[vd]
                    .ref_prov
                    .roots
                    .set(cr, ra.held_exact, None, false);
                self.ast.vardefs[vd].ref_root_known = true;
                let mut held = Roots::default();
                held.set(cr, ra.held_exact, None, ra.slot_read);
                self.record_store(
                    vd,
                    &held,
                    ra.byte_view,
                    (None, None, None),
                    (false, false, false),
                );
            }
            self.ast.fnspecs[spec].params.push(vd);
        }
        self.ast.fnspecs[spec].class_roots = classroots;

        for i in 0..self.ast.fnspecs[spec].roots.len() {
            let ra = self.ast.fnspecs[spec].roots[i].clone();
            if ra.owner_param < 0 {
                continue;
            }
            let op = ra.owner_param as usize;
            let parent = self.ref_root_of(self.ast.fnspecs[spec].params[op]);
            let t = match &self.ast.types[self.ast.fnspecs[spec].arg_types[op]].kind {
                TypeKind::Ref { sub, .. } => Some(*sub),
                _ => None,
            };
            if let (Some(parent_vd), Some(sub_ty)) = (parent, t) {
                let comp_id = self.root_component(parent_vd, sub_ty, ra.owner_field);
                let cls_idx = ra.cls as usize;
                let old = self.ast.fnspecs[spec].class_roots[cls_idx];
                self.ast.fnspecs[spec].class_roots[cls_idx] = comp_id;
                for &p in &self.ast.fnspecs[spec].params {
                    for a in &mut self.ast.vardefs[p].ref_prov.roots.alts {
                        if a.root == Some(old) {
                            a.root = Some(comp_id);
                        }
                    }
                }
            }
        }

        let mut heldset = HashSet::new();
        let sf_params_len = self.ast.functions[sf].params.len();
        let views_len = self.ast.fnspecs[spec].views.len();
        for i in 0..sf_params_len.min(views_len) {
            let va = self.ast.fnspecs[spec].views[i].clone();
            if va.cls < 0 {
                continue;
            }
            let pt = self.ast.fnspecs[spec].arg_types[i];
            let vd = self.ast.fnspecs[spec].params[i];
            let pt_sub = match &self.ast.types[pt].kind {
                TypeKind::Ref { sub, .. } => *sub,
                _ => continue,
            };
            let mut vr = None;
            if va.cls > 0 {
                let cls_idx = va.cls as usize;
                if self.ast.fnspecs[spec].class_roots[cls_idx] == usize::MAX {
                    let rv = self.ast.new_var_def(
                        self.ast.functions[sf].params[i].name.clone(),
                        Line::default(),
                    );
                    self.ast.vardefs[rv].depth = va.depth;
                    self.ast.vardefs[rv].class_from = argvals
                        .as_ref()
                        .and_then(|avs| avs[i].held.roots.root(&self.ast.vardefs));
                    self.ast.vardefs[rv].class_pools = va.pools.clone();
                    self.ast.vardefs[rv].grow_shrink = va.grow_shrink;
                    self.ast.vardefs[rv].gs_via = va.gs_via;
                    self.ast.vardefs[rv].gs_elems = va.gs_elems.clone();
                    self.ast.fnspecs[spec].class_roots[cls_idx] = rv;
                }
                let rv_id = self.ast.fnspecs[spec].class_roots[cls_idx];
                let mut reach = self.ast.vardefs[rv_id].class_reach.clone();
                self.reached_through_refs(pt_sub, &mut reach);
                self.ast.vardefs[rv_id].class_reach = reach;
                self.ast.vardefs[rv_id].pool_class = false;
                self.ast.vardefs[rv_id]
                    .class_pools
                    .retain(|p| va.pools.contains(p));
                self.ast.vardefs[rv_id].content_byte_view |= va.byte_view;
                if matches!(self.ast.types[pt_sub].kind, TypeKind::Slice { .. }) || !va.held_exact {
                    exactrefs[cls_idx] = false;
                }
                vr = Some(rv_id);
            }
            let slot = self.ref_root_of(vd);
            let Some(slot_id) = slot else {
                continue;
            };
            if !heldset.insert(slot_id) {
                continue;
            }
            let holder = !matches!(self.ast.types[pt_sub].kind, TypeKind::Slice { .. });
            let h = if holder {
                if let Some(sh) = self.ast.vardefs[slot_id].held_holder {
                    self.reset_local(sh)
                } else {
                    let new_h = self.ast.new_var_def(
                        self.ast.functions[sf].params[i].name.clone(),
                        Line::default(),
                    );
                    self.ast.vardefs[slot_id].held_holder = Some(new_h);
                    new_h
                }
            } else if let Some(ss) = self.ast.vardefs[slot_id].held_slice {
                self.reset_local(ss)
            } else {
                let new_h = self.ast.new_var_def(
                    self.ast.functions[sf].params[i].name.clone(),
                    Line::default(),
                );
                self.ast.vardefs[slot_id].held_slice = Some(new_h);
                new_h
            };
            self.ast.vardefs[h].name = self.ast.functions[sf].params[i].name.clone();
            self.ast.vardefs[h].ty = Some(pt_sub);
            self.ast.vardefs[h].line = self.ast.functions[sf].line;
            self.ast.vardefs[h].depth = self.ast.vardefs[vd].depth;
            self.ast.vardefs[h].owner_spec = Some(spec);
            self.ast.vardefs[h].assigned = true;
            self.ast.vardefs[h].ref_root_known = true;
            if holder {
                if va.unknown {
                    self.ast.vardefs[h].contents.set_unknown();
                } else {
                    self.ast.vardefs[h]
                        .contents
                        .set(vr, va.held_exact, None, false);
                }
                self.ast.vardefs[h].content_byte_view = va.byte_view;
                continue;
            }
            if va.unknown {
                self.ast.vardefs[h].ref_prov.roots.set_unknown();
            } else {
                self.ast.vardefs[h]
                    .ref_prov
                    .roots
                    .set(vr, true, None, va.slot_read);
            }
            self.ast.vardefs[h].ref_prov.writable = va.writable;
            self.ast.vardefs[h].ref_prov.reusable = va.reusable;
            self.ast.vardefs[h].ref_prov.byte_view = va.byte_view;
            self.ast.vardefs[h].ref_prov.fresh_view = va.byte_view;
        }

        self.seed_component_pools(spec, &exactrefs);

        let readthrough = |tc: &Self, k: usize| -> bool {
            let Some(avs) = argvals.as_deref() else {
                return false;
            };
            let mut any = false;
            let n_params = tc.ast.functions[sf].params.len().min(avs.len());
            for (i, av) in avs.iter().take(n_params).enumerate() {
                if i < tc.ast.fnspecs[spec].views.len()
                    && tc.ast.fnspecs[spec].views[i].cls == k as i32
                {
                    return false;
                }
                if tc.ast.fnspecs[spec]
                    .roots
                    .get(i)
                    .is_some_and(|ra| ra.cls == k as i32)
                {
                    if !tc.ast.types[tc.ast.fnspecs[spec].arg_types[i]].is_ref_or_slice() {
                        return false;
                    }
                    if av.prov.roots.alts.len() != 1 || av.prov.roots.alts[0].exact {
                        return false;
                    }
                    let Some(r) = av.prov.roots.alts[0].root else {
                        return false;
                    };
                    if tc.ast.vardefs[r].class_from.is_none() {
                        return false;
                    }
                    if !tc.ast.vardefs[r].pool_class {
                        match tc.threadedclasses.get(&r) {
                            Some(tc_entry) => {
                                if tc_entry.broken || tc_entry.bounded {
                                    return false;
                                }
                            }
                            None => return false,
                        }
                    }
                    any = true;
                }
            }
            any
        };

        if self.ast.fnspecs[spec].rounds == 0 {
            for k in 1..self.ast.fnspecs[spec].class_roots.len() {
                let cr = self.ast.fnspecs[spec].class_roots[k];
                if cr == usize::MAX || self.ast.vardefs[cr].pool_class {
                    continue;
                }
                if exactrefs.get(k).copied().unwrap_or(false) {
                    self.note_threaded_class(cr);
                } else if readthrough(self, k) {
                    self.note_threaded_class(cr);
                    if let Some(tc_entry) = self.threadedclasses.get_mut(&cr) {
                        tc_entry.bounded = true;
                    }
                }
            }
        }

        let sf_line = self.ast.functions[sf].line;
        if self.ast.functions[sf].has_rets && !self.ast.fnspecs[spec].rets_known {
            let rets = self.ast.functions[sf].rets.clone();
            for rt in rets {
                let mut ct = self.subst(rt);
                if crate::ast::types::is_rel_ref(&self.ast.types[rt]) {
                    let sf_name = self.ast.functions[sf].name.clone();
                    let ct_str = self.type_str(ct);
                    let loaded = self.load_type(ct);
                    let load_str = self.type_str(loaded);
                    self.error_line(sf_line, format!("function {sf_name} cannot return {ct_str}: a result is a value, never a relative reference (§3.9); return {load_str}, which a relative slot receiving it encodes"));
                }
                ct = self.value_type(ct);
                self.validate_type(ct, sf_line, ValidPos::Ret);
                self.ast.fnspecs[spec].rets.push(ct);
            }
            self.ast.fnspecs[spec].rets_known = true;
        }
        if !self.ast.fnspecs[spec].rets_known
            && self
                .ast
                .surface
                .lit_regions
                .contains(&self.ast.functions[sf].name)
            && let Some(t) = self.region_want.take()
        {
            self.ast.fnspecs[spec].rets.push(t);
            self.ast.fnspecs[spec].rets_known = true;
        }

        if self.ast.fnspecs[spec].body.is_none() {
            let body_node = self.ast.functions[sf].body.unwrap();
            let cloned = crate::clone::clone_tree(self.ast, body_node);
            self.ast.fnspecs[spec].body = Some(cloned);
        }
        let body_node = self.ast.fnspecs[spec].body.unwrap();
        let (nscopes, nvars, nlocalfns, nblockpos) = (
            self.scopes.len(),
            self.vars.len(),
            self.localfns.len(),
            self.blockpos.len(),
        );
        let (ntypechain, nlater, building, savefit) = (
            self.typechain.len(),
            self.laterpointees.len(),
            self.typesbuilding,
            self.fitnode,
        );
        let mut abandoned = false;

        let res = catch_unwind(AssertUnwindSafe(|| {
            self.blockpos.push(BlockPos {
                block: body_node,
                idx: 0,
                scopeidx: self.scopes.len() - 1,
            });
            self.check_stmts(body_node);
            let tail = self.ast.tail_of(body_node);
            if let Some(mut tail_node) = tail {
                let asvalue = !(self.ast.fnspecs[spec].rets_known
                    && self.ast.fnspecs[spec].rets.is_empty())
                    && !self.is_valueless_tail(tail_node);
                if !asvalue {
                    self.check_stmt_expr(tail_node);
                    if self.reachable
                        && self.ast.fnspecs[spec].rets_known
                        && !self.ast.fnspecs[spec].rets.is_empty()
                    {
                        let sf_name = &self.ast.functions[sf].name;
                        let at = self.ast.functions[sf].name_at;
                        self.error_line(at, format!("function {sf_name} must return value(s)"));
                    }
                } else {
                    let expected = if self.ast.fnspecs[spec].rets_known
                        && self.ast.fnspecs[spec].rets.len() == 1
                    {
                        Some(self.ast.fnspecs[spec].rets[0])
                    } else {
                        None
                    };
                    let save_inreturn = self.inreturn;
                    self.inreturn = true;
                    let save_retframe = self.retframe.replace(self.frames.len() - 1);
                    let save_retvalnode = self.retvalnode;
                    self.retvalnode = Some(tail_node);
                    let rdest0 = self.result_dest(spec, 0);
                    let save_curdst = std::mem::replace(&mut self.curdst, rdest0);
                    let save_multidestnode = self.multidestnode;
                    self.multidestnode = Some(tail_node);
                    let n_rets = self.ast.fnspecs[spec].rets.len().max(1);
                    let mut dests = Vec::with_capacity(n_rets);
                    for i in 0..n_rets {
                        dests.push(self.result_dest(spec, i));
                    }
                    let save_multidests = std::mem::replace(&mut self.multidests, dests);
                    // A `with` region's value is its body's, as a block's is
                    // (effects §3.2): not copied implicitly (§4.1).
                    let region = self.is_region_fn(Some(sf));
                    let tv = if self.ast.fnspecs[spec].rets_known {
                        self.check_value(&mut tail_node, expected, false, false, false)
                    } else {
                        self.check_inferred_result(&mut tail_node, spec)
                    };
                    if region && self.is_non_fixed_lvalue(&tv) {
                        self.implicit_copy_error(tail_node);
                    }
                    if let NodeKind::Block {
                        tail: ref mut bt, ..
                    } = self.ast.nodes[body_node].kind
                    {
                        *bt = Some(tail_node);
                    }
                    self.multidests = save_multidests;
                    self.multidestnode = save_multidestnode;
                    self.curdst = save_curdst;
                    self.retvalnode = save_retvalnode;
                    self.inreturn = save_inreturn;
                    self.retframe = save_retframe;
                    if self.reachable {
                        if tv
                            .ty
                            .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Void))
                        {
                            if self.ast.fnspecs[spec].rets_known
                                && !self.ast.fnspecs[spec].rets.is_empty()
                            {
                                // At the tail that yields nothing.
                                let sf_name = &self.ast.functions[sf].name;
                                let at = self.ast.nodes[tail_node].line;
                                self.error_line(
                                    at,
                                    format!("function {sf_name} must return value(s)"),
                                );
                            }
                        } else {
                            let mut vals = vec![tv];
                            self.record_return(spec, &mut vals, tail_node);
                            self.note_exit(fi, None);
                            self.reachable = false;
                        }
                    }
                }
            }
            self.finish_block(body_node);
        }));

        if let Err(payload) = res {
            match payload.downcast::<TcAbort>() {
                Ok(abort) => {
                    if !self.ast.functions[sf].broken {
                        std::panic::resume_unwind(abort);
                    }
                    abandoned = true;
                    self.frames.truncate(fi + 1);
                    self.scopes.truncate(nscopes);
                    self.vars.truncate(nvars);
                    self.truncate_localfns(nlocalfns);
                    self.blockpos.truncate(nblockpos);
                    self.typechain.truncate(ntypechain);
                    self.laterpointees.truncate(nlater);
                    self.typesbuilding = building;
                    self.fitnode = savefit;
                    self.reachable = false;
                }
                Err(other) => std::panic::resume_unwind(other),
            }
        }

        if abandoned {
            if let Some(ex) = &mut self.frames[fi].exits {
                ex.reached = true;
            }
            let n_rets = self.ast.fnspecs[spec].rets.len();
            self.ast.fnspecs[spec]
                .record
                .ret_roots
                .resize(n_rets, RetRoot::default());
            for rr in &mut self.ast.fnspecs[spec].record.ret_roots {
                rr.alts.set_unknown();
                rr.writable = true;
                rr.set = true;
            }
        } else if self.reachable {
            self.note_exit(fi, None);
            if self.ast.fnspecs[spec].rets_known && !self.ast.fnspecs[spec].rets.is_empty() {
                let sf_name = &self.ast.functions[sf].name;
                let at = self.ast.functions[sf].name_at;
                self.error_line(
                    at,
                    format!("function {sf_name} can fall off the end without returning value(s)"),
                );
            }
        }
        let exits = self.frames[fi].exits.take().unwrap_or_default();
        self.ast.fnspecs[spec].rets_known = true;
        if !abandoned {
            self.named_result_copy_warning(spec);
            self.check_named_result_uses(spec);
        }
        self.pop_scope();
        self.frames.pop();
        self.enter_catch_frame(sf, false);
        for (v, n) in outernarrowed {
            self.ast.vardefs[v].narrowed = n;
        }
        for (v, m) in outerassigned {
            self.ast.vardefs[v].maybe_assigned = m;
        }
        if exits.reached {
            for (i, &v) in exits.vars.iter().enumerate() {
                self.ast.vardefs[v].assigned = exits.assigned[i];
                self.ast.vardefs[v].maybe_assigned = exits.maybeassigned[i];
            }
        }
        self.ast.fnspecs[spec].record.may_return = exits.reached;
        self.reachable = savereach;
        self.record_env_exits(spec);
        self.ast.fnspecs[spec].in_progress = false;
        self.ast.fnspecs[spec].record.event_end = self.storeevents.len();
        self.ast.fnspecs[spec].rounds += 1;
        self.cur = self.outerbodies.pop().unwrap();
        self.curdst = save_curdst;
        self.callresultdsts = save_callresultdsts;
        self.callresulttype = save_callresulttype;
        self.constslot = save_constslot;
        self.inreturn = save_inreturn;
    }
}
