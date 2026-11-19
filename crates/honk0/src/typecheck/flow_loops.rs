use std::collections::HashSet;

use crate::ast::types::{fits_int_storage, int_bits, int_range};
use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_loop_body(&mut self, body: NodeId) {
        self.blockpos.push(BlockPos {
            block: body,
            idx: 0,
            scopeidx: self.scopes.len() - 1,
        });
        self.check_stmts(body);
        let tail = match &self.ast.nodes[body].kind {
            NodeKind::Block { tail, .. } => *tail,
            _ => unreachable!(),
        };
        if let Some(t) = tail {
            self.check_stmt_expr(t);
        }
        self.finish_block(body);
    }

    pub fn check_loop_passes<F: FnMut(&mut Self)>(
        &mut self,
        x: NodeId,
        head: &mut FlowState,
        mut pass: F,
    ) -> Scope {
        let entry = head.clone();
        let firstbase = self.storeevents.len();
        let warnbase = self.cur.pendingwarnings.len();
        let mut settled = false;
        let mut sc;
        let mut passes = 0;
        loop {
            if passes >= 16 {
                self.error(
                    x,
                    "this loop's checking does not settle (internal limit of 16 passes)",
                );
            }
            passes += 1;
            self.restore_flow(head);
            self.cur.pendingwarnings.truncate(warnbase);
            self.cur.looppasses.push(LoopPass {
                scopeidx: self.scopes.len(),
                firstbase,
                eventbase: self.storeevents.len(),
                settled,
                changed: false,
                sawunbound: false,
                deferred: false,
            });
            self.push_scope(ScopeKind::Loop, Some(x));
            pass(self);
            if self.reachable {
                let saved = self.save_flow();
                let last_idx = self.scopes.len() - 1;
                let joined = if self.scopes[last_idx].backedges {
                    let prev = self.scopes[last_idx].backedge.clone();
                    self.join_flow(&prev, &saved)
                } else {
                    saved
                };
                self.scopes[last_idx].backedge = joined;
                self.scopes[last_idx].backedges = true;
            }
            sc = self.scopes.last().cloned().unwrap();
            self.pop_scope();
            let lp = self.cur.looppasses.pop().unwrap();
            let next = if sc.backedges {
                self.join_flow(&entry, &sc.backedge)
            } else {
                entry.clone()
            };
            // A first pass that stored into a slice or excl parameter's
            // storage runs once more: the next iteration may read it back,
            // and that storage is live until the function returns (§5.1).
            let stored = passes == 1 && self.stored_behind_view_or_excl_param(lp.eventbase);
            let changed = lp.changed || !self.same_flow(&next, head) || stored;
            *head = next;
            if changed {
                continue;
            }
            if settled || !(lp.sawunbound || lp.deferred) {
                break;
            }
            settled = true;
        }
        self.restore_flow(head);
        if !self.warnings_held() {
            self.flush_warnings();
        }
        sc
    }

    pub fn check_loop(&mut self, x: NodeId, expected: Option<TypeId>, wantvalue: bool) -> Val {
        let mut head = self.save_flow();
        let onpath = self.argpath == Some(x);
        let onjoin = self.joinpath == Some(x);
        let body = match self.ast.nodes[x].kind {
            NodeKind::LoopExpr { body } => body,
            _ => unreachable!(),
        };
        let sc = self.check_loop_passes(x, &mut head, |tc| {
            tc.ast.nodes[x].breaks.clear();
            if wantvalue {
                let s = tc.scopes.last_mut().unwrap();
                s.breakexpected = expected;
                s.breakdest = tc.curdst.clone();
                s.onargpath = onpath;
                s.onjoinpath = onjoin;
                s.inreturn = tc.inreturn;
            }
            tc.check_loop_body(body);
        });
        self.join_break_flow(&sc, false);
        self.reachable = sc.hasbreak;
        if !wantvalue || sc.breaktype.is_none() {
            return self.void_val();
        }
        let curdepth = self.cur_depth();
        self.check_branch_root(&sc.breakvalue, curdepth, x, "loop");
        if onjoin {
            sc.breakvalue
        } else {
            self.temp_copy(&sc.breakvalue)
        }
    }

    pub fn check_while(&mut self, x: NodeId) {
        let (cond, body) = match self.ast.nodes[x].kind {
            NodeKind::While { cond, body } => (cond, body),
            _ => unreachable!(),
        };
        let mut head = self.save_flow();
        let mut exit = FlowState::default();
        let sc = self.check_loop_passes(x, &mut head, |tc| {
            tc.check_cond(cond);
            // The loop ends when its condition is false: the negated
            // condition narrows there (§3.8, §6.4).
            let entry = tc.save_flow();
            tc.narrow_cond(cond, false);
            exit = tc.save_flow();
            tc.restore_flow(&entry);
            tc.narrow_cond(cond, true);
            tc.check_loop_body(body);
        });
        self.restore_flow(&exit);
        self.join_break_flow(&sc, true);
    }

    fn pastend(&mut self, end: NodeId, vartype: TypeId) -> bool {
        let intstorage = match self.ast.types[vartype].kind {
            TypeKind::PrimInt(is) => is,
            _ => unreachable!(),
        };
        if int_bits(intstorage) >= 64 {
            return false;
        }
        let mut named = false;
        self.const_expr_names(end, "", &mut |_tc, _n, _w| {
            named = true;
        });
        let mut c = Val::default();
        let mut literal = false;
        let mut visiting = HashSet::new();
        !named
            && self.const_int_value(end, &mut c, &mut literal, &mut visiting, None)
            && literal
            && !c.uns
            && c.ival == int_range(intstorage).1 + 1
    }

    pub fn check_for(&mut self, x: NodeId) {
        let saved_inreturn = self.inreturn;
        self.inreturn = false;
        let (mut by_ref, var, idx_var, idx_at, var_type, idx_type, iter, body) =
            match &self.ast.nodes[x].kind {
                NodeKind::ForLoop {
                    by_ref,
                    var,
                    idx_var,
                    idx_at,
                    var_type,
                    idx_type,
                    iter,
                    body,
                } => (
                    *by_ref,
                    var.clone(),
                    idx_var.clone(),
                    *idx_at,
                    *var_type,
                    *idx_type,
                    *iter,
                    *body,
                ),
                _ => unreachable!(),
            };
        let line = self.ast.nodes[x].line;
        let check_written = |tc: &mut Self, te: Option<TypeId>, what: &str| -> Option<TypeId> {
            let te = te?;
            let t = tc.subst(te);
            tc.validate_type(t, line, ValidPos::Local as i32);
            if !tc.is_int_t(t) {
                let ts = tc.type_str(t);
                tc.error(
                    x,
                    format!("a for loop's {what} takes an integer type, not {ts}"),
                );
            }
            Some(t)
        };
        let vartype = check_written(self, var_type, "binder");
        let idxtype = check_written(self, idx_type, "index binder");

        let mut bindtype: Option<TypeId> = None;
        let mut elemtype: Option<TypeId> = None;
        let mut iterprov = Prov::default();
        let mut contents = ReadBack::default();
        let mut intemp = false;

        if matches!(self.ast.nodes[iter].kind, NodeKind::RangeExpr { .. }) {
            self.ast.nodes[x].iter_kind = IterKind::Range as i32;
            if by_ref {
                self.error(x, "cannot iterate an integer range by reference");
            }
            let (mut r_lo, mut r_hi) = match self.ast.nodes[iter].kind {
                NodeKind::RangeExpr { lo, hi } => (lo, hi),
                _ => unreachable!(),
            };
            if let Some(vt) = vartype {
                self.check_value(&mut r_lo, Some(vt), true, false, false);
                if self.pastend(r_hi, vt) {
                    self.check_int_any(r_hi);
                    let i64_ty = self.ast.int_types[IntStorage::I64 as usize];
                    self.ast.nodes[iter].expr_type = Some(i64_ty);
                    self.ast.nodes[r_hi].expr_type = Some(i64_ty);
                } else {
                    self.check_value(&mut r_hi, Some(vt), true, false, false);
                    self.ast.nodes[iter].expr_type = Some(vt);
                }
                if let NodeKind::RangeExpr {
                    ref mut lo,
                    ref mut hi,
                } = self.ast.nodes[iter].kind
                {
                    *lo = r_lo;
                    *hi = r_hi;
                }
                bindtype = Some(vt);
            } else {
                let mut lo = self.check_int_any(r_lo);
                let mut hi = self.check_int_any(r_hi);
                let lot = self.ast.nodes[r_lo].expr_type;
                let hit = self.ast.nodes[r_hi].expr_type;
                let arr = if lot.is_some_and(|t| self.ast.types[t].is_index_t())
                    && hit.is_some_and(|t| self.ast.types[t].is_index_t())
                    && self.ast.types[lot.unwrap()].ix.as_ref().and_then(|i| i.arr)
                        == self.ast.types[hit.unwrap()].ix.as_ref().and_then(|i| i.arr)
                {
                    self.ast.types[lot.unwrap()].ix.as_ref().and_then(|i| i.arr)
                } else {
                    None
                };
                let lo_ty = lo.ty.unwrap();
                let hi_ty = hi.ty.unwrap();
                let ct = self.unify_numeric(
                    iter,
                    TType::DotDot,
                    &mut lo,
                    &mut hi,
                    (lo_ty, hi_ty),
                    false,
                );
                if let Some(ct) = ct {
                    self.retype_operands(&mut r_lo, &mut r_hi, &mut lo, &mut hi, ct);
                    self.ast.nodes[iter].expr_type = Some(ct);
                    bindtype = Some(ct);
                    if let Some(arr_var) = arr
                        && self.is_int_t(ct)
                        && let TypeKind::PrimInt(is) = self.ast.types[ct].kind
                        && is.is_unsigned()
                    {
                        bindtype = Some(self.ast.index_type_of(is, arr_var, false, line));
                    }
                }
                if let NodeKind::RangeExpr {
                    ref mut lo,
                    ref mut hi,
                } = self.ast.nodes[iter].kind
                {
                    *lo = r_lo;
                    *hi = r_hi;
                }
            }
        } else {
            let iv = self.check_v(iter, None);
            self.no_untyped_empty_array(&iv, iter, "a for loop");
            self.ast.nodes[iter].expr_type = iv.ty;
            let mut t = iv.ty.unwrap();
            iterprov = iv.prov.clone();
            intemp = self.temp_contents(&iv, &mut contents);
            if let TypeKind::Ref { sub, optional, .. } = self.ast.types[t].kind
                && !optional
            {
                let ref_cq = self.ast.types[t].cq;
                t = sub;
                if ref_cq || self.ast.types[t].cq || !iterprov.writable {
                    iterprov.writable = false;
                    iterprov.const_path = true;
                }
                iterprov.roots.clear_reads();
                if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                    iterprov = self.slot_view(&iv, t);
                }
            }
            t = self.load_type(t);
            self.require_complete(t, line);
            if self.is_int_t(t) {
                self.ast.nodes[x].iter_kind = IterKind::Count as i32;
                if by_ref {
                    self.error(x, "cannot iterate an integer count by reference");
                }
                let mut nv = self.decay_ref(&iv);
                self.ast.nodes[iter].expr_type = nv.ty;
                let is = match self.ast.types[t].kind {
                    TypeKind::PrimInt(s) => s,
                    _ => unreachable!(),
                };
                bindtype = Some(
                    if let Some(ix) = &self.ast.types[t].ix
                        && let Some(arr_id) = ix.arr
                    {
                        self.ast.index_type_of(is, arr_id, false, line)
                    } else {
                        t
                    },
                );
                if let Some(vt) = vartype {
                    if !self.pastend(iter, vt) {
                        self.must_fit(&mut nv, iter, vt);
                        if nv.litint {
                            self.retype_branches(iter, vt);
                        }
                        self.ast.nodes[iter].expr_type = Some(vt);
                    }
                    bindtype = Some(vt);
                }
            } else if matches!(
                self.ast.types[t].kind,
                TypeKind::Array { .. } | TypeKind::Slice { .. }
            ) {
                if vartype.is_some() {
                    self.error(x, "an array's element binds at its element type; a type on a for loop's binder is for an integer range or count");
                }
                let elem = match self.ast.types[t].kind {
                    TypeKind::Array { sub, .. } => sub,
                    TypeKind::Slice { sub } => sub,
                    _ => unreachable!(),
                };
                elemtype = Some(elem);
                if intemp {
                    self.no_rel_ref_temp_read(iter, t, elem);
                }
                self.ast.nodes[x].iter_kind =
                    if matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
                        IterKind::Array as i32
                    } else {
                        IterKind::Slice as i32
                    };
                if by_ref && self.class_of(elem) != SizeClass::Fixed {
                    self.warn(
                        x,
                        "redundant &: elements of this type bind by reference without it (§4.1)",
                    );
                }
                by_ref = by_ref || self.class_of(elem) != SizeClass::Fixed;
                if by_ref && !matches!(self.ast.types[elem].kind, TypeKind::Ref { .. }) {
                    bindtype = Some(self.ast.ref_to(elem, line, false));
                } else {
                    if self.has_rel_ref_t(elem, false)
                        && !matches!(self.ast.types[elem].kind, TypeKind::Ref { .. })
                    {
                        self.error(x, "elements containing relative references require the &x binding form (copies are not supported)");
                    }
                    bindtype = Some(self.load_type(elem));
                }
            } else {
                let ts = self.type_str(t);
                self.error(x, format!("cannot iterate a value of type {ts}"));
            }

            let iterkind = self.ast.nodes[x].iter_kind;
            if let Some(it) = idxtype
                && (iterkind == IterKind::Array as i32 || iterkind == IterKind::Slice as i32)
            {
                let mut len = 1i64 << 48;
                if let TypeKind::Array {
                    akind, size_expr, ..
                } = self.ast.types[t].kind
                    && (akind == ArrayKind::Fixed
                        || (akind == ArrayKind::Limited && size_expr.is_some()))
                {
                    len = self.array_size(t);
                } else if let TypeKind::Array {
                    len_storage: Some(ls),
                    ..
                } = self.ast.types[t].kind
                    && ls != IntStorage::Varint
                {
                    // A declared length type bounds the count (§13.2).
                    len = len.min(int_range(ls).1.saturating_add(1));
                }
                let it_is = match self.ast.types[it].kind {
                    TypeKind::PrimInt(is) => is,
                    _ => unreachable!(),
                };
                if len > 0 && !fits_int_storage(len - 1, false, it_is) {
                    let reach_str = if len == 1i64 << 48 {
                        "2^48 - 1".to_string()
                    } else {
                        (len - 1).to_string()
                    };
                    let ts = self.type_str(t);
                    let idx_ts = self.type_str(it);
                    self.error(x, format!("an index into {ts} can reach {reach_str}, which {idx_ts} does not hold; bind the index as an i64 and convert it with `as` (§6.5)"));
                }
            }
        }
        let iterkind = self.ast.nodes[x].iter_kind;
        if !idx_var.is_empty()
            && iterkind != IterKind::Array as i32
            && iterkind != IterKind::Slice as i32
        {
            self.error_line(idx_at, "a range or count takes no index binder");
        }

        let bindtype = bindtype.unwrap();
        let readback = self.is_ref_or_slice(bindtype)
            && elemtype.is_some()
            && (!by_ref || matches!(self.ast.types[elemtype.unwrap()].kind, TypeKind::Ref { .. }));
        if readback {
            iterprov.writable =
                self.slot_load_writable(elemtype.unwrap(), iterprov.writable, iterprov.const_path);
        }
        let seqprov = iterprov.clone();
        let mut head = self.save_flow();
        let sc = self.check_loop_passes(x, &mut head, |tc| {
            if readback {
                let slotread = tc.slot_readable(elemtype.unwrap());
                let rb = tc.read_back_root(
                    elemtype.unwrap(),
                    &seqprov.roots,
                    seqprov.byte_view,
                    if intemp { Some(&contents) } else { None },
                    slotread,
                    true,
                );
                iterprov.roots.take_alts(&rb);
                for a in &mut iterprov.roots.alts {
                    a.slotread = slotread;
                }
            }
            let prev_vdef = tc.ast.nodes[x].vdef;
            let vd = tc.new_var(&var, Some(bindtype), line, false, prev_vdef);
            tc.ast.vardefs[vd].assigned = true;
            tc.ast.vardefs[vd].maybe_assigned = true;
            tc.ast.vardefs[vd].copy_bind = (tc.ast.nodes[x].iter_kind == IterKind::Array as i32
                || tc.ast.nodes[x].iter_kind == IterKind::Slice as i32)
                && !by_ref;
            if !tc.is_ref_or_slice(bindtype) && tc.holds_plain_ref(bindtype) {
                let mut held = if intemp {
                    contents.roots.clone()
                } else {
                    tc.held_at(&iterprov.roots, true)
                };
                if !intemp {
                    for a in &mut held.alts {
                        a.slotread = true;
                    }
                }
                let saved_fitnode = tc.fitnode;
                tc.fitnode = Some(x);
                let src = if intemp {
                    contents.from
                } else {
                    tc.holder_source(&iterprov.roots)
                };
                tc.record_store(
                    vd,
                    &held,
                    iterprov.byte_view,
                    (None, src, None),
                    (false, false, false),
                );
                tc.fitnode = saved_fitnode;
            }
            if tc.is_ref_or_slice(bindtype) {
                tc.bind_prov(vd, &iterprov);
            }
            tc.ast.nodes[x].vdef = Some(vd);
            if !idx_var.is_empty() {
                let idx_ty = idxtype.unwrap_or(tc.ast.int_types[IntStorage::I64 as usize]);
                let prev_idxdef = tc.ast.nodes[x].idx_def;
                let idx = tc.new_var(&idx_var, Some(idx_ty), line, false, prev_idxdef);
                tc.ast.vardefs[idx].assigned = true;
                tc.ast.vardefs[idx].maybe_assigned = true;
                tc.ast.nodes[x].idx_def = Some(idx);
            }
            tc.check_loop_body(body);
        });
        self.join_break_flow(&sc, true);
        self.inreturn = saved_inreturn;
    }

    pub fn real_frame_index(&self) -> usize {
        for i in (0..self.frames.len()).rev() {
            if !self.frames[i].isfunval {
                return i;
            }
        }
        0
    }

    pub(crate) fn find_break_scope_raw(&self, forcontinue: bool) -> isize {
        let scopebase = self.frames.last().map_or(0, |f| f.scopebase);
        for i in (scopebase..self.scopes.len()).rev() {
            if self.scopes[i].kind == ScopeKind::Loop {
                return i as isize;
            }
            if !forcontinue && self.scopes[i].kind == ScopeKind::Block {
                return i as isize;
            }
            if self.scopes[i].kind == ScopeKind::Fn {
                break;
            }
            if self.scopes[i].kind == ScopeKind::Expansion {
                return -2;
            }
            if self.scopes[i].kind == ScopeKind::Defer {
                return -3;
            }
        }
        -1
    }

    pub fn find_break_scope(&self, forcontinue: bool) -> Option<usize> {
        let raw = self.find_break_scope_raw(forcontinue);
        if raw >= 0 { Some(raw as usize) } else { None }
    }

    pub fn jump_leaves_defer(&mut self, at: NodeId, what: &str) -> ! {
        self.error(at, format!("{what} cannot leave a defer body (§6.6)"));
    }

    fn stored_behind_view_or_excl_param(&self, base: usize) -> bool {
        let Some(spec) = self.cur_real_frame().spec else {
            return false;
        };
        let behind: Vec<VarDefId> = self.ast.fnspecs[spec]
            .params
            .iter()
            .filter(|&&p| {
                self.ast.vardefs[p].ty.is_some_and(|t| {
                    matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
                        || self.ast.types[t].excl
                })
            })
            .filter_map(|&p| self.ref_root_of(p))
            .collect();
        let n_events = self.storeevents.len();
        behind.iter().any(|c| {
            self.stores_by_container
                .get(c)
                .and_then(|idxs| idxs.last())
                .is_some_and(|&last_idx| last_idx >= base && last_idx < n_events)
        })
    }
}
