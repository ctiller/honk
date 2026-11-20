use std::collections::HashSet;

use crate::ast::*;
use crate::token::IntStorage;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_match(&mut self, m: NodeId, expected: Option<TypeId>, wantvalue: bool) -> Val {
        let (scrutinee, mut arms) = match &self.ast.nodes[m].kind {
            NodeKind::MatchExpr { scrutinee, arms } => (*scrutinee, arms.clone()),
            _ => unreachable!(),
        };
        self.expand_arms(&mut arms);
        if arms.is_empty() {
            self.error(m, "match has no arms: its const for generated none");
        }
        let onpath = self.argpath == Some(m);
        let onjoin = self.joinpath == Some(m);

        let saved_inret = self.inreturn;
        self.inreturn = false;
        let saved_curdst = std::mem::take(&mut self.curdst);
        let mut sv = self.check_v(scrutinee, None);
        self.curdst = saved_curdst;
        self.inreturn = saved_inret;

        if let Some(sv_ty) = sv.ty
            && is_plain_ref(&self.ast.types[sv_ty])
            && let TypeKind::Ref { sub, .. } = self.ast.types[sv_ty].kind
        {
            let loaded_sub = self.load_type(sub);
            if is_int_t(&self.ast.types[loaded_sub]) {
                sv = self.decay_ref(&sv);
            }
        }
        self.ast.nodes[scrutinee].expr_type = sv.ty;
        let st = sv.ty.unwrap();

        let enumtype = if let TypeKind::Ref { sub, optional, .. } = self.ast.types[st].kind {
            if optional {
                self.error(
                    m,
                    "optional value must be narrowed (if/guard/assert), not matched",
                );
            }
            match self.ast.types[sub].kind {
                TypeKind::Enum { .. } => Some(sub),
                TypeKind::Variant { adt, .. } => Some(adt),
                _ => None,
            }
        } else {
            match self.ast.types[st].kind {
                TypeKind::Enum { .. } => Some(st),
                TypeKind::Variant { adt, .. } => Some(adt),
                _ => None,
            }
        };

        for arm in &arms {
            if let Some(pat) = &arm.pat {
                for pi in &pat.items {
                    if let Some(owner) = pi.variant_owner
                        && (enumtype.is_none() || !self.same_adt(owner, enumtype.unwrap()))
                    {
                        let arm_body = arm.body.unwrap();
                        let pi_lo_str = self.expr_str(pi.lo);
                        let owner_str = self.type_str(owner);
                        let st_str = self.type_str(enumtype.unwrap_or(st));
                        let _ = arm_body;
                        self.error(
                            pi.lo,
                            format!(
                                "const for variant {pi_lo_str} belongs to {owner_str}, not {st_str}"
                            ),
                        );
                    }
                }
            }
        }

        let entry = self.save_flow();
        let mut result = Val::default();
        let mut resultreach = false;
        let mut first = true;
        let mut acc = FlowState::default();

        let hidden_mark = self.holder_flow.branch_hidden.len();
        let entry_contents = self.save_contents();
        let mut gathered = Vec::new();
        let mut do_arm = |tc: &mut Self, arm: &mut MatchArm, binder: Option<VarDefId>| {
            tc.restore_flow(&entry);
            tc.restore_contents(&entry_contents);
            let arm_lo = tc.storeevents.len();
            tc.push_scope(ScopeKind::Plain, None);
            if let Some(b) = binder {
                tc.vars.push(b);
            }
            let mut arm_body = arm.body.unwrap();
            let mut av = if wantvalue {
                let saved_arg = tc.argpath;
                if onpath {
                    tc.argpath = Some(arm_body);
                }
                let saved_join = tc.joinpath;
                if onjoin {
                    tc.joinpath = Some(arm_body);
                }
                let r = tc.check_value(
                    &mut arm_body,
                    expected,
                    false,
                    tc.copies_branch(expected),
                    false,
                );
                tc.argpath = saved_arg;
                tc.joinpath = saved_join;
                r
            } else {
                tc.check_stmt_expr(arm_body);
                tc.void_val()
            };
            arm.body = Some(arm_body);
            // The later arms are not reached from this one (§5.1).
            tc.holder_flow
                .branch_hidden
                .push((arm_lo, tc.storeevents.len(), arm_body));
            tc.gather_contents(&mut gathered, &entry_contents);
            let aflow = tc.save_flow();
            if !tc.reachable {
                av.ty = None;
            }
            tc.pop_scope();
            tc.check_branch_root(&av, tc.cur_depth(), arm_body, "match arm");
            if first {
                result = av;
                resultreach = aflow.reachable;
                acc = aflow;
                first = false;
            } else {
                result = tc.join_branches(
                    (&result, resultreach),
                    (&av, aflow.reachable),
                    arm_body,
                    wantvalue,
                    onjoin,
                );
                resultreach = resultreach || aflow.reachable;
                acc = tc.join_flow(&acc, &aflow);
            }
        };

        for arm in arms.iter().take(arms.len().saturating_sub(1)) {
            if let Some(p) = arm.pat.as_ref().filter(|p| p.is_wildcard) {
                self.error_line(p.at, "_ must be the last match arm");
            }
        }

        if let Some(enum_ty) = enumtype {
            let inst_id = self.get_enum_inst(enum_ty);
            let en = self.ast.enuminsts[inst_id].en;
            let n_vars = self.ast.enums[en].variants.len();
            let mut covered = vec![false; n_vars];
            let mut haswild = false;

            for arm in &mut arms {
                let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
                if is_wild {
                    haswild = true;
                    do_arm(self, arm, None);
                    continue;
                }
                arm.variants.clear();
                let items = arm
                    .pat
                    .as_ref()
                    .map(|p| p.items.clone())
                    .unwrap_or_default();
                let arm_body = arm.body.unwrap();

                for pi in &items {
                    let id_name = match &self.ast.nodes[pi.lo].kind {
                        NodeKind::Ident { name, .. } => name.clone(),
                        _ => {
                            self.error(pi.lo, "ADT match arms are variant names (or _)");
                        }
                    };
                    if pi.hi.is_some() || id_name.contains("::") {
                        self.error(pi.lo, "ADT match arms are variant names (or _)");
                    }
                    let found = self.ast.enums[en].find_variant(&id_name);
                    if found.is_none() && self.ast.enums[en].broken {
                        self.abandon();
                    }
                    let Some(vi) = found else {
                        let en_name = &self.ast.enums[en].name;
                        self.error(
                            pi.lo,
                            format!("enum {en_name} has no variant named {id_name}"),
                        );
                    };
                    if covered[vi] {
                        if arm.variants.contains(&vi) {
                            self.error(pi.lo, format!("variant {id_name} is listed twice"));
                        } else {
                            self.error(
                                pi.lo,
                                format!("variant {id_name} is already matched by an earlier arm"),
                            );
                        }
                    }
                    covered[vi] = true;
                    arm.variants.push(vi);
                }

                let vi0 = arm.variants[0];
                let mut binder = None;
                let pat_binder = arm
                    .pat
                    .as_ref()
                    .map(|p| p.binder.clone())
                    .unwrap_or_default();

                if !pat_binder.is_empty() {
                    let has_payload = self.ast.enums[en].variants[vi0].has_payload;
                    let generated = arm.generated;
                    let vi0_name = self.ast.enums[en].variants[vi0].name.clone();
                    if !has_payload && !generated {
                        self.error(
                            arm_body,
                            format!("variant {vi0_name} has no payload to bind"),
                        );
                    }
                    let m_line = self.ast.nodes[m].line;
                    let binder_at = arm.pat.as_ref().map(|p| p.binder_at);
                    let vt = self.ast.variant_type_of(enum_ty, vi0, m_line);
                    let b_vd = if let Some(prev) = arm.binder {
                        self.reset_local(prev)
                    } else {
                        self.ast.new_var_def(pat_binder.clone(), m_line)
                    };
                    let cur_depth = self.cur_depth();
                    let owner_spec = self.frames.last().and_then(|f| f.spec);
                    let vd = &mut self.ast.vardefs[b_vd];
                    vd.name = pat_binder.clone();
                    vd.line = m_line;
                    vd.depth = cur_depth + 1;
                    vd.owner_spec = owner_spec;
                    vd.assigned = true;
                    vd.maybe_assigned = true;

                    let byref = arm.pat.as_ref().is_some_and(|p| p.by_ref);
                    if byref {
                        let varmode = match self.ast.types[enum_ty].kind {
                            TypeKind::Enum { varmode, .. } => varmode,
                            _ => unreachable!(),
                        };
                        let en_name = self.ast.enums[en].name.clone();
                        let pat_at = items.first().map_or(arm_body, |pi| pi.lo);
                        if !varmode {
                            let msg = format!(
                                "cannot bind the payload of fixed-mode {en_name} by reference (§3.5); bind by value: {vi0_name} {pat_binder}"
                            );
                            match binder_at {
                                Some(l) => self.error_line(l, msg),
                                None => self.error(pat_at, msg),
                            }
                        }
                        if self.class_of(enum_ty) == SizeClass::Resizable {
                            let msg = if self.has_rel_ref_t(vt, false) {
                                format!(
                                    "cannot bind the payload of resizable {en_name} by reference: a whole assignment may replace its variant (§3.5); the payload of {vi0_name} holds self-relative references, which a copy does not keep (§3.9), so it cannot be bound: match {vi0_name} without a binder"
                                )
                            } else {
                                format!(
                                    "cannot bind the payload of resizable {en_name} by reference: a whole assignment may replace its variant (§3.5); bind by value: {vi0_name} {pat_binder}"
                                )
                            };
                            match binder_at {
                                Some(l) => self.error_line(l, msg),
                                None => self.error(arm_body, msg),
                            }
                        }
                        self.ast.vardefs[b_vd].ty = Some(self.ast.ref_to(vt, m_line, false));
                        self.bind_prov(b_vd, &sv.prov);
                        let mut held = ReadBack::default();
                        if self.temp_contents(&sv, &mut held) {
                            self.no_rel_ref_temp_read(scrutinee, enum_ty, vt);
                        }
                    } else {
                        if self.has_rel_ref_t(vt, false) {
                            let msg = if self.class_of(enum_ty) == SizeClass::Resizable {
                                let en_name = self.ast.enums[en].name.clone();
                                format!(
                                    "payload of {vi0_name} contains self-relative references, which a copy does not keep (§3.9), and resizable {en_name} binds its payloads only by value (§3.5, §8.1), so it cannot be bound: match {vi0_name} without a binder"
                                )
                            } else {
                                format!(
                                    "payload of {vi0_name} contains self-relative references; bind it by reference (&{pat_binder})"
                                )
                            };
                            match binder_at {
                                Some(l) => self.error_line(l, msg),
                                None => self.error(arm_body, msg),
                            }
                        }
                        self.ast.vardefs[b_vd].ty = Some(vt);
                        self.ast.vardefs[b_vd].is_var = false;
                        self.ast.vardefs[b_vd].copy_bind = true;
                        if self.holds_plain_ref(vt) {
                            let mut contents = ReadBack::default();
                            let intemp = self.temp_contents(&sv, &mut contents);
                            let mut held = if intemp {
                                contents.roots.clone()
                            } else {
                                self.held_at(&sv.prov.roots, true)
                            };
                            if !intemp {
                                for a in &mut held.alts {
                                    a.slotread = true;
                                }
                            }
                            let saved = self.fitnode;
                            self.fitnode = Some(m);
                            let hsrc = if intemp {
                                contents.from
                            } else {
                                self.holder_source(&sv.prov.roots)
                            };
                            self.record_store(
                                b_vd,
                                &held,
                                sv.prov.byte_view,
                                (None, hsrc, None),
                                (false, false, false),
                            );
                            self.fitnode = saved;
                        }
                    }
                    binder = Some(b_vd);
                    arm.binder = binder;
                }
                do_arm(self, arm, binder);
            }
            if !haswild {
                for (i, &is_cov) in covered.iter().enumerate() {
                    if !is_cov {
                        let en_name = &self.ast.enums[en].name;
                        let vname = &self.ast.enums[en].variants[i].name;
                        self.error(m, format!("match does not cover variant {en_name}.{vname}"));
                    }
                }
            }
        } else {
            let loaded_st = self.load_type(st);
            if is_int_t(&self.ast.types[loaded_st]) {
                let sit = match self.ast.types[loaded_st].kind {
                    TypeKind::PrimInt(s) => s,
                    _ => unreachable!(),
                };
                let mut haswild = false;
                let mut earlier: Vec<(u64, u64)> = Vec::new();

                for arm in &mut arms {
                    let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
                    if is_wild {
                        haswild = true;
                        do_arm(self, arm, None);
                        continue;
                    }
                    let pat_binder = arm
                        .pat
                        .as_ref()
                        .map(|p| p.binder.clone())
                        .unwrap_or_default();
                    if !pat_binder.is_empty() {
                        let p0 = arm.pat.as_ref().unwrap().items[0].lo;
                        let p0_str = self.expr_str(p0);
                        self.error(
                            p0,
                            format!("constant pattern {p0_str} has no payload to bind"),
                        );
                    }
                    arm.ranges.clear();
                    let items = arm
                        .pat
                        .as_ref()
                        .map(|p| p.items.clone())
                        .unwrap_or_default();

                    for pi in &items {
                        let mut ul = false;
                        let mut uh = false;

                        let pattern_value = |tc: &mut Self, n: NodeId, uns: &mut bool| -> i64 {
                            let un_child = match tc.ast.nodes[n].kind {
                                NodeKind::Unary { expr, .. } => Some(expr),
                                _ => None,
                            };
                            let target_node = un_child.unwrap_or(n);
                            if let NodeKind::Ident {
                                ref name, ref ns, ..
                            } = tc.ast.nodes[target_node].kind
                            {
                                let (id_name, id_ns) = (name.clone(), ns.clone());
                                tc.const_name(target_node, "match pattern");
                                let g = tc.lookup_var(&id_name, &id_ns, None);
                                if g.is_none() {
                                    tc.error(
                                        n,
                                        format!("unknown constant {id_name} in an integer match"),
                                    );
                                }
                            }
                            let mut v = Val::default();
                            let mut literal = false;
                            let mut visiting = HashSet::new();
                            let mut use_ctx = ConstUse {
                                at: n,
                                what: "match pattern",
                                named: None,
                            };
                            if !tc.const_int_value(
                                n,
                                &mut v,
                                &mut literal,
                                &mut visiting,
                                Some(&mut use_ctx),
                            ) {
                                tc.error(
                                    n,
                                    "constant integer expression expected for match pattern",
                                );
                            }
                            if v.notconst && fits_int_storage(v.litlo, false, sit) {
                                v.ival = wrap_storage(v.ival, sit);
                                v.uns = sit == IntStorage::U64 && v.ival < 0;
                            }
                            *uns = v.uns;
                            v.ival
                        };

                        let r_lo = pattern_value(self, pi.lo, &mut ul);
                        let end = if let Some(hi) = pi.hi {
                            pattern_value(self, hi, &mut uh)
                        } else {
                            r_lo
                        };

                        if sit != IntStorage::U64
                            && (!fits_int_storage(r_lo, ul, sit)
                                || (pi.hi.is_some() && !fits_int_storage(end, uh, sit)))
                        {
                            let st_str = self.type_str(st);
                            self.error(
                                pi.lo,
                                format!("match pattern does not fit the scrutinee type {st_str}"),
                            );
                        }

                        let mut r = ArmRange { lo: r_lo, hi: r_lo };
                        if pi.hi.is_some() {
                            let is_empty = if sit == IntStorage::U64 {
                                (end as u64) <= (r_lo as u64)
                            } else {
                                end <= r_lo
                            };
                            if is_empty {
                                self.error(pi.lo, "empty range in match pattern");
                            }
                            r.hi = ((end as u64).wrapping_sub(1)) as i64;
                        }

                        let key = |v: i64| -> u64 {
                            if sit == IntStorage::U64 {
                                v as u64
                            } else {
                                (v as u64) ^ (1u64 << 63)
                            }
                        };

                        let klo = key(r.lo);
                        let khi = key(r.hi);

                        let written = |tc: &Self, pitem: &PatItem| -> String {
                            if let Some(hi) = pitem.hi {
                                format!("{}..{}", tc.expr_str(pitem.lo), tc.expr_str(hi))
                            } else {
                                tc.expr_str(pitem.lo)
                            }
                        };
                        let is_lit = |tc: &Self, pitem: &PatItem| -> bool {
                            matches!(tc.ast.nodes[pitem.lo].kind, NodeKind::IntLit { .. })
                                && (pitem.hi.is_none()
                                    || matches!(
                                        tc.ast.nodes[pitem.hi.unwrap()].kind,
                                        NodeKind::IntLit { .. }
                                    ))
                        };
                        let shown = |tc: &Self, pitem: &PatItem, rng: &ArmRange| -> String {
                            if is_lit(tc, pitem) {
                                return written(tc, pitem);
                            }
                            let num = |v: i64| -> String {
                                if sit == IntStorage::U64 {
                                    (v as u64).to_string()
                                } else {
                                    v.to_string()
                                }
                            };
                            let w = written(tc, pitem);
                            let lo_s = num(rng.lo);
                            let hi_s = if pitem.hi.is_some() {
                                format!("..{}", num((rng.hi as u64).wrapping_add(1) as i64))
                            } else {
                                String::new()
                            };
                            format!("{w} ({lo_s}{hi_s})")
                        };

                        for &(a, b) in &earlier {
                            if a <= klo && khi <= b {
                                let sh = shown(self, pi, &r);
                                self.error(pi.lo, format!("match pattern {sh} never matches: earlier arms match all of its values"));
                            }
                        }

                        for (j, rj) in arm.ranges.iter().enumerate() {
                            let pj = &items[j];
                            if klo.max(key(rj.lo)) > khi.min(key(rj.hi)) {
                                continue;
                            }
                            let w_pi = written(self, pi);
                            let w_pj = written(self, pj);
                            if w_pi == w_pj {
                                self.error(pi.lo, format!("match pattern {w_pi} is listed twice"));
                            }
                            if is_lit(self, pi) && is_lit(self, pj) {
                                self.error(
                                    pi.lo,
                                    format!("match patterns {w_pj} and {w_pi} overlap"),
                                );
                            }
                        }
                        arm.ranges.push(r);
                    }

                    for r in &arm.ranges {
                        earlier.push((
                            if sit == IntStorage::U64 {
                                r.lo as u64
                            } else {
                                (r.lo as u64) ^ (1u64 << 63)
                            },
                            if sit == IntStorage::U64 {
                                r.hi as u64
                            } else {
                                (r.hi as u64) ^ (1u64 << 63)
                            },
                        ));
                    }
                    earlier.sort_unstable();
                    let mut merged: Vec<(u64, u64)> = Vec::new();
                    for kr in earlier {
                        if merged.is_empty()
                            || (merged.last().unwrap().1 != u64::MAX
                                && kr.0 > merged.last().unwrap().1 + 1)
                        {
                            merged.push(kr);
                        } else {
                            merged.last_mut().unwrap().1 = merged.last().unwrap().1.max(kr.1);
                        }
                    }
                    earlier = merged;
                    do_arm(self, arm, None);
                }
                if !haswild {
                    self.error(m, "integer match requires a _ arm");
                }
            } else {
                let st_str = self.type_str(st);
                self.error(
                    scrutinee,
                    format!("cannot match on a value of type {st_str}"),
                );
            }
        }

        if let NodeKind::MatchExpr {
            arms: ref mut dst_arms,
            ..
        } = self.ast.nodes[m].kind
        {
            *dst_arms = arms;
        }

        self.holder_flow.branch_hidden.truncate(hidden_mark);
        if !first {
            self.restore_flow(&acc);
            self.restore_contents(&gathered);
        }
        self.reachable = resultreach;
        if !wantvalue {
            return self.void_val();
        }
        if onjoin {
            result
        } else {
            self.temp_copy(result)
        }
    }

    pub fn check_early_block(
        &mut self,
        x: NodeId,
        expected: Option<TypeId>,
        wantvalue: bool,
    ) -> Val {
        let body = match self.ast.nodes[x].kind {
            NodeKind::EarlyBlock(body) => body,
            _ => unreachable!(),
        };
        let onpath = self.argpath == Some(x);
        let onjoin = self.joinpath == Some(x);
        self.ast.nodes[x].breaks.clear();
        self.push_scope(ScopeKind::Block, Some(x));
        if wantvalue {
            let last = self.scopes.last_mut().unwrap();
            last.breakexpected = expected;
            last.breakdest = self.curdst.clone();
            last.onargpath = onpath;
            last.onjoinpath = onjoin;
            last.inreturn = self.inreturn;
        }
        self.blockpos.push(BlockPos {
            block: body,
            idx: 0,
            scopeidx: self.scopes.len() - 1,
        });
        self.check_stmts(body);
        let mut v = self.void_val();
        let tail = match self.ast.nodes[body].kind {
            NodeKind::Block { tail, .. } => tail,
            _ => unreachable!(),
        };
        if let Some(mut t_node) = tail {
            if wantvalue {
                let saved_arg = self.argpath;
                if onpath {
                    self.argpath = Some(t_node);
                }
                let saved_join = self.joinpath;
                if onjoin {
                    self.joinpath = Some(t_node);
                }
                v = self.check_value(
                    &mut t_node,
                    expected,
                    false,
                    self.copies_branch(expected),
                    false,
                );
                self.argpath = saved_arg;
                self.joinpath = saved_join;
            } else {
                self.check_stmt_expr(t_node);
            }
            if let NodeKind::Block { ref mut tail, .. } = self.ast.nodes[body].kind {
                *tail = Some(t_node);
            }
        } else if wantvalue
            && self.reachable
            && expected.is_some_and(|e| !matches!(self.ast.types[e].kind, TypeKind::Void))
        {
            self.error(body, "block used as a value must end in an expression");
        }
        if !self.reachable {
            v.ty = None;
        }
        self.finish_block(body);
        let sc = self.scopes.last().cloned().unwrap();
        self.pop_scope();
        self.ast.nodes[body].expr_type = Some(v.ty.unwrap_or(self.ast.void_type));
        self.join_break_flow(&sc, true);
        self.reachable = self.reachable || sc.hasbreak;
        if !wantvalue {
            return self.void_val();
        }
        if let Some(t_node) = tail {
            self.check_branch_root(&v, self.cur_depth(), t_node, "block");
        }
        if sc.breaktype.is_some() {
            self.check_branch_root(&sc.breakvalue, self.cur_depth(), x, "block");
        }
        let mut r = if sc.breaktype.is_some() {
            self.join_branches(
                (&v, v.ty.is_some()),
                (&sc.breakvalue, true),
                x,
                wantvalue,
                onjoin,
            )
        } else {
            v
        };
        if r.ty.is_none() {
            r.ty = Some(self.ast.void_type);
        }
        if onjoin { r } else { self.temp_copy(r) }
    }
}
