use super::state::*;
use crate::ast::*;
use crate::token::{ArrayKind, IntStorage, TType};

const IK_RANGE: i32 = 0;
const IK_COUNT: i32 = 1;
const MAXTRIPBOUND: i64 = 64;
const MAXTRIPBODY: usize = 32;

impl<'a> CodeGen<'a> {
    fn is_ref(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
    }
    fn is_slice(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Slice { .. })
    }
    fn is_aggr(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Array { .. } | TypeKind::Struct { .. }
        )
    }
    fn is_fixed_arr(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Array { akind, .. } if akind == ArrayKind::Fixed)
    }
    fn is_rel(&self, t: TypeId) -> bool {
        matches!(self.ast.types[t].kind, TypeKind::Ref { len_storage: Some(s), .. } if s != IntStorage::Varint)
    }
    fn dst_stk(s: String, t: TypeId, lenlv: String) -> Dst {
        Dst {
            k: DstKind::Stack,
            s,
            t: Some(t),
            lenlv,
            ..Default::default()
        }
    }
    fn dst_lv(s: String, t: TypeId) -> Dst {
        Dst {
            k: DstKind::LValue,
            s,
            t: Some(t),
            ..Default::default()
        }
    }

    pub fn cg_early_block_x(&mut self, n: NodeId) -> String {
        self.ctl_val_x(n)
    }

    pub fn cg_early_block_any(&mut self, n: NodeId, d: &Dst) {
        if let NodeKind::EarlyBlock(body) = self.ast.nodes[n].kind {
            self.push_sc(SC_BLOCK);
            let si = self.cscopes.len() - 1;
            let lbl = self.lbl();
            self.cscopes[si].brklbl = lbl.clone();
            self.l("{");
            self.ind += 1;
            self.enter_dst(si, d);
            self.gen_block_inner(body, d.clone(), 0, -1);
            let brk = self.cscopes.last().map(|s| s.usedbrk).unwrap_or(false);
            self.pop_sc();
            self.ind -= 1;
            self.l("}");
            if brk {
                self.l(format!("{lbl}:;"));
            }
            self.termjump = false;
        }
    }

    pub fn cg_inline_block_x(&mut self, n: NodeId) -> String {
        self.ctl_val_x(n)
    }

    pub fn cg_inline_block_emit_body(&mut self, n: NodeId, d: &Dst) {
        if let NodeKind::InlineBlock { body, sf, .. } = self.ast.nodes[n].kind {
            let named = self.open_ib_nrvo(n, d);
            if named.is_some() {
                *self.openat.entry(d.s.clone()).or_insert(0) += 1;
            }
            let first = self.gen_inline_args(body);
            self.push_sc(SC_IB);
            let si = self.cscopes.len() - 1;
            let lbl = self.lbl();
            self.cscopes[si].ibsf = Some(sf);
            self.cscopes[si].brklbl = lbl.clone();
            self.push_sc(SC_PLAIN);
            self.l("{");
            self.ind += 1;
            self.enter_dst(si, d);
            if named.is_some() {
                self.cscopes[si].open0 -= 1;
            }
            self.gen_block_inner(body, d.clone(), first, si as i32);
            self.pop_sc();
            self.ind -= 1;
            self.l("}");
            let brk = self.cscopes.last().map(|s| s.usedbrk).unwrap_or(false);
            self.pop_sc();
            if brk {
                self.l(format!("{lbl}:;"));
            }
            if let Some(name) = named {
                self.nrvo.remove(&name);
                if let Some(cnt) = self.openat.get_mut(&d.s) {
                    *cnt -= 1;
                }
            }
            self.termjump = false;
        }
    }

    pub fn cg_inline_block_any(&mut self, n: NodeId, d: &Dst) {
        let (et, ln) = (self.ast.nodes[n].expr_type, self.ast.nodes[n].line);
        if let Some(from) = self.adt_from(n) {
            self.gen_adt_adapted(from, et.unwrap(), d, ln, move |cg, nd| {
                cg.cg_inline_block_emit_body(n, nd)
            });
            return;
        }
        let rt = if let NodeKind::InlineBlock { spec: sp, .. } = self.ast.nodes[n].kind
            && self.ast.fnspecs[sp].rets.len() == 1
        {
            Some(self.ast.fnspecs[sp].rets[0])
        } else {
            None
        };
        let want = d.t.or(et);
        if d.k != DstKind::Discard
            && let (Some(rt_t), Some(want_t)) = (rt, want)
            && matches!(self.ast.types[rt_t].kind, TypeKind::Array { .. })
            && self.is_slice(want_t)
        {
            let lv = if self.is_resz(rt_t) {
                let mut stk = String::new();
                let h = self.rz_temp(rt_t, &mut stk);
                let nd = Self::dst_stk(stk.clone(), rt_t, self.rz_len_lv(rt_t, &h));
                self.cg_inline_block_emit_body(n, &nd);
                self.rz_temp_loc(rt_t, &h, &stk)
            } else if self.is_bytes_t(rt_t) {
                let mut stk = String::new();
                let base = self.bytes_temp(&mut stk);
                self.cg_inline_block_emit_body(n, &Self::dst_stk(stk, rt_t, String::new()));
                self.bytes_loc(&base, rt_t, &Loc::default())
            } else {
                let mut s = self.t();
                self.fixed_local(rt_t, &mut s, "", false);
                self.cg_inline_block_emit_body(n, &Self::dst_lv(s.clone(), rt_t));
                Loc {
                    t: Some(rt_t),
                    val: true,
                    s,
                    ..Default::default()
                }
            };
            let x = self.load_loc(lv, want_t, ln);
            if d.k == DstKind::LValue {
                self.l(format!("{} = {x};", d.s));
            } else {
                self.emit_val_store(&d.s, want_t, &x);
            }
            return;
        }
        self.cg_inline_block_emit_body(n, d);
    }

    pub fn cg_call_any(&mut self, n: NodeId, d: &Dst) {
        let (et, ln) = (self.ast.nodes[n].expr_type, self.ast.nodes[n].line);
        if d.k == DstKind::Stack {
            self.gen_construct(n, &d.s, d.t.or(et), &d.lenlv);
            return;
        }
        if let Some(from) = self.adt_from(n) {
            self.gen_adt_adapted(from, et.unwrap(), d, ln, move |cg, d2| {
                cg.gen_call_as(n, from, d2)
            });
            return;
        }
        let rets = self.emit_call(n, d.clone(), None);
        let et_u = et.unwrap();
        let is_varint = matches!(
            self.ast.types[et_u].kind,
            TypeKind::PrimInt(IntStorage::Varint)
        );
        if !rets.is_empty()
            && !self.is_void_t(et)
            && (!self.is_bytes_t(et_u) || is_varint || self.is_ref(et_u))
        {
            let r0 = self.call_val0(n, &rets[0], d.t);
            if d.k == DstKind::LValue && d.t.is_some_and(|t| self.is_rel(t)) {
                let ds = format!("(uint8_t *)&{}", d.s);
                self.emit_rel_store_at(&ds, d.t.unwrap(), &r0, ln, false, RelFacts::default());
            } else if d.k == DstKind::LValue && r0 != d.s {
                self.l(format!("{} = {r0};", d.s));
            }
        }
    }

    pub fn cg_while_x(&mut self, n: NodeId) -> String {
        self.fail(self.ast.nodes[n].line, "internal: While as value")
    }

    pub fn cg_while_any(&mut self, n: NodeId, _d: &Dst) {
        self.gen_stmt2(n);
    }

    pub fn cg_while_stmt(&mut self, n: NodeId) {
        let (countdown, node) = (self.ast.nodes[n].countdown, &self.ast.nodes[n]);
        let (hoist_refs, hoist_fields) = (node.hoist_refs.clone(), node.hoist_fields.clone());
        if let NodeKind::While { cond, body } = node.kind {
            let d = Dst::default();
            self.with_view_scope(&hoist_refs, &hoist_fields, |cg| {
                if countdown && let NodeKind::Binary { op, lhs, rhs } = cg.ast.nodes[cond].kind {
                    let var = if op == TType::Gt { lhs } else { rhs };
                    let vd = cg.ast.nodes[var].vdef.unwrap();
                    let lv = cg.gen_loc(var);
                    let ct = cg.ct(cg.ast.vardefs[vd].ty.unwrap(), true);
                    let (nv, j) = (cg.t(), cg.t());
                    cg.l("/* loop shape: countdown counted up */");
                    cg.l(format!("{ct} {nv} = {};", lv.s));
                    let (lvs, cts, nvs, js) = (lv.s.clone(), ct.clone(), nv.clone(), j.clone());
                    let forhead = format!("for ({ct} {j} = 0; {j} < {nv}; {j}++) {{");
                    cg.gen_loop_body(
                        move |c| c.l(format!("{lvs} = ({cts})({nvs} - 1 - {js});")),
                        body,
                        d,
                        &forhead,
                        (None, 1),
                        Vec::new(),
                    );
                    return;
                }
                cg.gen_loop_body(
                    |c| {
                        let si = c.cscopes.len() - 1;
                        let brklbl = c.cscopes[si].brklbl.clone();
                        c.gen_branch(cond, false, brklbl, -1);
                        c.cscopes[si].usedbrk = true;
                    },
                    body,
                    d,
                    "",
                    (Some(cond), 0),
                    Vec::new(),
                );
            });
        }
    }

    pub fn cg_loop_expr_x(&mut self, n: NodeId) -> String {
        self.ctl_val_x(n)
    }

    pub fn cg_loop_expr_any(&mut self, n: NodeId, d: &Dst) {
        let (hoist_refs, hoist_fields) = (
            self.ast.nodes[n].hoist_refs.clone(),
            self.ast.nodes[n].hoist_fields.clone(),
        );
        if let NodeKind::LoopExpr { body } = self.ast.nodes[n].kind {
            let d = d.clone();
            self.with_view_scope(&hoist_refs, &hoist_fields, |cg| {
                cg.gen_loop_body(|_| {}, body, d, "", (None, 0), Vec::new());
            });
        }
    }

    pub fn cg_for_loop_x(&mut self, n: NodeId) -> String {
        self.fail(self.ast.nodes[n].line, "internal: ForLoop as value")
    }

    pub fn cg_for_loop_any(&mut self, n: NodeId, _d: &Dst) {
        self.gen_stmt2(n);
    }

    pub fn cg_for_loop_stmt(&mut self, n: NodeId) {
        if self.bulk_default_loop(n) {
            return;
        }
        let (d, node) = (Dst::default(), &self.ast.nodes[n]);
        let (hoist_refs, hoist_fields) = (node.hoist_refs.clone(), node.hoist_fields.clone());
        let (vdef, idxdef, iter_kind) = (node.vdef.unwrap(), node.idx_def, node.iter_kind);
        let (fixed_len, len_bound, len_exact) = (node.fixed_len, node.len_bound, node.len_exact);
        let (iter, body) = match node.kind {
            NodeKind::ForLoop { iter, body, .. } => (iter, body),
            _ => unreachable!(),
        };
        self.with_view_scope(&hoist_refs, &hoist_fields, |cg| {
            let mut iv = cg.local_name(vdef);
            let ix = idxdef.map(|id| cg.local_name(id)).unwrap_or_default();
            if iter_kind == IK_RANGE || iter_kind == IK_COUNT {
                let (r_lo, r_hi) = match cg.ast.nodes[iter].kind {
                    NodeKind::RangeExpr { lo, hi } => (Some(lo), hi),
                    _ => (None, iter),
                };
                let ct = cg.ast.nodes[iter].expr_type.unwrap();
                let ict = cg.ct(ct, true);
                let lov = if let Some(lo) = r_lo {
                    let (lov_str, lo_x) = (cg.t(), cg.gen_x(lo));
                    cg.l(format!("{ict} {lov_str} = {lo_x};"));
                    lov_str
                } else {
                    "0".into()
                };
                let (hiv, hi_x) = (cg.t(), cg.gen_x(r_hi));
                cg.l(format!("{ict} {hiv} = {hi_x};"));
                if !ix.is_empty() { cg.l(format!("int64_t {ix} = 0;")); }
                let wide = cg.int_storage_of(ct) != cg.int_storage_of(cg.ast.vardefs[vdef].ty.unwrap());
                let ctr = if wide { cg.t() } else { iv.clone() };
                let step = if ix.is_empty() {
                    format!("{ctr}++")
                } else {
                    format!("{ctr}++, {ix}++")
                };
                let k = cg.block_size(n);
                if k != 0 {
                    let zero = r_lo.is_none_or(|lo| matches!(cg.ast.nodes[lo].kind, NodeKind::IntLit { val: 0, is_uns: false, .. }));
                    cg.l(format!("{ict} {ctr} = {lov};"));
                    let at_least = cg.at_least_left(ct, &hiv, &ctr, k, zero);
                    let vct = cg.ct(cg.ast.vardefs[vdef].ty.unwrap(), true);
                    let (iv_b, ctr_b, cond_s) = (iv.clone(), ctr.clone(), format!("{ctr} < {hiv}"));
                    cg.gen_blocked(n, k, &at_least, &step, &mut move |c: &mut Self| {
                        if wide { c.l(format!("{vct} {iv_b} = ({vct}){ctr_b};")); }
                    }, &cond_s);
                    return;
                }
                let vct = cg.ct(cg.ast.vardefs[vdef].ty.unwrap(), true);
                let (iv_cl, ctr_cl) = (iv.clone(), ctr.clone());
                let binders = if let Some(id) = idxdef { vec![vdef, id] } else { vec![vdef] };
                let forhead = format!("for ({ict} {ctr} = {lov}; {ctr} < {hiv}; {step}) {{");
                cg.gen_loop_body(move |c| {
                    if wide { c.l(format!("{vct} {iv_cl} = ({vct}){ctr_cl};")); }
                }, body, d, &forhead, (None, 0), binders);
                return;
            }
            let mut lv = cg.gen_loc(iter);
            if cg.is_ref(lv.t.unwrap()) { cg.deref_loc(&mut lv); }
            let mut v = cg.array_view(&lv);
            let memlen = v.len.contains('*') || v.len.contains("->");
            if fixed_len && memlen {
                let (nv, bv) = (cg.t(), cg.t());
                cg.l(format!("int64_t {nv} = {};", v.len));
                if v.typedelems {
                    let ect = cg.ct(v.elem.unwrap(), true);
                    cg.l(format!("{ect} *{bv} = {};", v.elems));
                } else {
                    cg.l(format!("uint8_t *{bv} = (uint8_t *)({});", v.elems));
                }
                v.len = nv;
                v.elems = bv;
            }
            let moves = !fixed_len && (cg.is_slice(lv.t.unwrap()) || lv.viaref);
            let typedix = idxdef.is_some_and(|id| cg.int_storage_of(cg.ast.vardefs[id].ty.unwrap()) != IntStorage::I64);
            let gi = if ix.is_empty() || typedix { cg.t() } else { ix.clone() };
            let (et, held) = (cg.ast.vardefs[vdef].ty.unwrap(), cg.is_ref(v.elem.unwrap()));
            let fixedarr = cg.is_fixed_arr(lv.t.unwrap());
            let (mut bound, mut exitlen) = (format!("({})", v.len), false);
            let n_cnt = crate::clone::walk::count_nodes(cg.ast, body);
            let small_trip = !fixedarr && len_bound >= 0 && !len_exact && len_bound <= MAXTRIPBOUND;
            if small_trip && n_cnt <= MAXTRIPBODY {
                bound = format!("{len_bound}");
                exitlen = true;
                cg.l(format!("/* loop shape: trip count bounded by {len_bound} */"));
            }
            let esz = cg.fixed_size(v.elem.unwrap());
            let binders = if let Some(id) = idxdef { vec![vdef, id] } else { vec![vdef] };
            let testlen = |c: &mut Self| {
                if exitlen {
                    let si = c.cscopes.len() - 1;
                    let (brklbl, vlen) = (c.cscopes[si].brklbl.clone(), &v.len);
                    c.l(format!("if ({gi} >= ({vlen})) goto {brklbl};"));
                    c.cscopes[si].usedbrk = true;
                }
            };
            if !cg.is_fix(v.elem.unwrap()) {
                let (p, ve) = (cg.t(), &v.elems);
                cg.l(format!("uint8_t *{p} = (uint8_t *)({ve});"));
                let mut at = String::new();
                if moves { at = cg.t(); cg.l(format!("uint8_t *{at} = {p};")); }
                let ln = cg.ast.nodes[n].line;
                let sz_init = cg.size_x(v.elem.unwrap(), &p);
                let forhead = format!("for (int64_t {gi} = 0; {gi} < {bound}; {gi}++, {p} += {sz_init}) {{");
                cg.gen_loop_body(|c| {
                    testlen(c);
                    if moves {
                        let e = c.t();
                        let cur_elems = c.array_view(&lv).elems;
                        c.l(format!("uint8_t *{e} = (uint8_t *)({cur_elems});\nif ({e} != {at}) {{\n  {at} = {e};\n  {p} = {e};"));
                        let (k, sz_x) = (c.t(), c.size_x(v.elem.unwrap(), &p));
                        c.l(format!("  for (int64_t {k} = 0; {k} < {gi}; {k}++) {p} += {sz_x};\n}}"));
                    }
                    if typedix {
                        let ict = c.ct(c.ast.vardefs[idxdef.unwrap()].ty.unwrap(), true);
                        c.l(format!("{ict} {ix} = ({ict}){gi};"));
                    }
                    if held {
                        let (el, vct) = (Loc { t: v.elem, s: p.clone(), ..Default::default() }, c.ct(et, true));
                        let val = c.load_loc(el, et, ln);
                        c.l(format!("{vct} {iv} = {val};"));
                    } else if !c.ast.vardefs[vdef].copy_bind {
                        c.l(format!("uint8_t *{iv} = {p};"));
                    }
                }, body, d, &forhead, (None, 0), binders);
                return;
            }
            let forhead = format!("for (int64_t {gi} = 0; {gi} < {bound}; {gi}++) {{");
            cg.gen_loop_body(|c| {
                testlen(c);
                if typedix {
                    let ict = c.ct(c.ast.vardefs[idxdef.unwrap()].ty.unwrap(), true);
                    c.l(format!("{ict} {ix} = ({ict}){gi};"));
                }
                let elems = if moves { c.array_view(&lv).elems } else { v.elems.clone() };
                let ve = v.elem.unwrap();
                let elem = if v.typedelems {
                    format!("{elems}[{gi}]")
                } else {
                    let ect = c.ct(ve, true);
                    format!("(*({ect} *)(({elems}) + {gi} * {esz}))")
                };
                if !c.ast.vardefs[vdef].copy_bind && !held {
                    let ect = c.ct(et, true);
                    c.l(format!("{ect} {iv} = &{elem};"));
                } else if c.is_rel(ve) {
                    let (fa, off, ect, rct) = (c.t(), c.t(), c.ct(et, true), c.rel_ct(ve));
                    c.l(format!("uint8_t *{fa} = (uint8_t *)&{elem};"));
                    c.l(format!("int64_t {off} = (int64_t)*({rct} *)({fa});"));
                    let org = c.rel_origin(ve, &fa);
                    let tgt = format!("({ect})({org} + {off})");
                    let rhs = if c.is_optional(ve) {
                        format!("{off} ? {tgt} : NULL")
                    } else {
                        tgt
                    };
                    c.l(format!("{ect} {iv} = {rhs};"));
                } else {
                    c.fixed_local(et, &mut iv, &elem, true);
                    c.vnames.insert(vdef, iv.clone());
                }
            }, body, d, &forhead, (None, 0), binders);
        });
    }

    pub fn cg_var_decl_stmt(&mut self, n: NodeId) {
        let inline_arg = self.ast.nodes[n].inline_arg;
        let defs = self.ast.nodes[n].defs.clone();
        if let NodeKind::VarDecl { ref inits, .. } = self.ast.nodes[n].kind {
            let inits = inits.clone();
            if defs.len() > 1 && inits.len() == 1 {
                let mut dsts = Vec::new();
                for &d in &defs {
                    let ty = self.ast.vardefs[d].ty.unwrap();
                    if self.is_resz(ty) || self.is_bytes_t(ty) {
                        dsts.push(self.decl_stack_local(d, true));
                    } else {
                        let mut name = self.local_name(d);
                        self.fixed_local(ty, &mut name, "", true);
                        self.vnames.insert(d, name.clone());
                        dsts.push(Self::dst_lv(name, ty));
                    }
                }
                self.emit_call_into(inits[0], &mut dsts);
                return;
            }
            for (i, &d) in defs.iter().enumerate() {
                let init = inits.get(i).copied();
                self.bind_local(d, init, !inline_arg);
            }
        }
    }

    pub fn cg_assign_stmt(&mut self, n: NodeId) {
        let (pointee, ln) = (self.ast.nodes[n].pointee, self.ast.nodes[n].line);
        if let NodeKind::Assign { op, lhs, rhs } = self.ast.nodes[n].kind {
            let quiet =
                op == TType::Assign && !pointee && self.quiet_value(rhs) && !self.has_stmts(lhs);
            let mut lv = if quiet || !self.stable_dest(lhs) {
                self.gen_loc_now(lhs)
            } else {
                self.gen_loc(lhs)
            };
            if pointee {
                self.deref_loc(&mut lv);
            }
            let t = lv.t.unwrap();
            if lv.val {
                if !quiet && (lv.viaref || lv.ispref || !self.stable_dest(lhs)) {
                    let (p, lvs) = (self.t(), &lv.s);
                    let ct = if lv.ispref {
                        "gs_pref".into()
                    } else {
                        self.ct(t, true)
                    };
                    self.l(format!("{ct} *{p} = &({lvs});"));
                    lv.s = format!("(*{p})");
                }
            } else if !self.is_resz(t) {
                let p = self.t();
                self.l(format!("uint8_t *{p} = {};", lv.s));
                lv.s = p;
            } else if lv.viaref && !lv.lenlv.is_empty() {
                let p = self.t();
                self.l(format!("gs_i64 *{p} = &({});", lv.lenlv));
                lv.lenlv = format!("(*{p})");
            }
            if lv.viaref && self.is_resz(t) && !lv.stk.is_empty() && !self.cacheable_stk(&lv.stk) {
                let s = self.t();
                self.l(format!("gs_stack *{s} = {};", lv.stk));
                lv.stk = s;
            }
            if op == TType::DotAssign {
                self.gen_rebind(n, lv);
                return;
            }
            if op != TType::Assign {
                let old = if self.has_stmts(rhs) {
                    self.snapshot(t, &lv.s)
                } else {
                    lv.s.clone()
                };
                if self.is_aggr(t) {
                    let r = self.gen_pure_val(rhs);
                    let rhst = self.operand_t(self.ast.nodes[rhs].expr_type.unwrap());
                    let unk = std::mem::discriminant(&self.ast.types[rhst].kind)
                        != std::mem::discriminant(&self.ast.types[t].kind);
                    self.gen_elemwise_into(t, op, ln, (&old, &r), &lv.s, (false, unk));
                    return;
                }
                let r = self.gen_x(rhs);
                let (old_ref, r_paren) = (&old, format!("({r})"));
                let x = if let Some(dv) = self.as_division(n) {
                    let raw = self.arith_x(op, t, (old_ref, &r), ln, false, (old_ref, &r_paren));
                    self.fixed_div_x(&dv, old_ref, |_| raw.clone(), ln)
                } else {
                    self.arith_x(op, t, (old_ref, &r), ln, false, (old_ref, &r_paren))
                };
                self.l(format!("{} = {x};", lv.s));
                return;
            }
            if self.is_rel(t) {
                self.gen_rel_assign(lv, lhs, rhs, ln);
                return;
            }
            if self.is_resz(t) {
                let (top, lvs) = (self.top_w(&lv.stk), &lv.s);
                if self.is_frame_obj(t) && lv.val {
                    let base = self.fo_tail_hdr(t, lvs);
                    self.l(format!("{top} = {base}.base;"));
                    self.gen_construct(rhs, &lv.stk, Some(t), lvs);
                    return;
                }
                self.l(format!("{top} = {lvs};"));
                if self.is_frame_obj(t) {
                    self.gen_fo_as_bytes(rhs, &lv.stk, t, &lv.lenlv);
                } else {
                    self.gen_construct(rhs, &lv.stk, Some(t), &lv.lenlv);
                }
                return;
            }
            if !lv.val {
                let mut srcstk = String::new();
                let src = self.gen_ptr(rhs, Some(&mut srcstk));
                let (nn, cap, loc_a) = (self.t(), self.limited_cap(&lv), self.loc_args(ln));
                self.l(format!("int64_t {nn} = (int64_t)*(gs_u32 *)({src} + 4);"));
                self.l(format!(
                    "if ({nn} > {cap}) gs_abort(GS_E_CAPACITY, {loc_a});"
                ));
                self.l(format!("*(gs_u32 *)(({}) + 4) = (uint32_t){nn};", lv.s));
                let sub_ty = match self.ast.types[t].kind {
                    TypeKind::Array { sub, .. } => sub,
                    _ => t,
                };
                let fsz = self.fixed_size(sub_ty);
                self.l(format!(
                    "GS_MEMCPY(({}) + 8, {src} + 8, (size_t)({nn} * {fsz}));",
                    lv.s
                ));
                return;
            }
            if matches!(self.ast.nodes[rhs].kind, NodeKind::Ident { .. })
                && !lv.ispref
                && self.whole_store(t)
                && (self.is_fixed_arr(t)
                    || !matches!(self.ast.types[t].kind, TypeKind::Array { .. }))
            {
                let x = self.gen_xd(rhs, t);
                if Self::is_cname(&x) {
                    self.store_whole(&format!("&{}", lv.s), t, &x);
                } else {
                    self.l(format!("{} = {x};", lv.s));
                }
                return;
            }
            self.gen_any(rhs, Self::dst_lv(lv.s, t));
        }
    }

    pub fn cg_inc_dec_stmt(&mut self, n: NodeId) {
        if let NodeKind::IncDec { op, lhs: expr } = self.ast.nodes[n].kind {
            let mut lv = self.gen_loc(expr);
            if self.is_ref(lv.t.unwrap()) {
                self.deref_loc(&mut lv);
            }
            let top = if op == TType::Inc {
                TType::Plus
            } else {
                TType::Minus
            };
            let x = self.arith_x(
                top,
                lv.t.unwrap(),
                (&lv.s, "1"),
                self.ast.nodes[n].line,
                false,
                ("", ""),
            );
            self.l(format!("{} = {x};", lv.s));
        }
    }

    pub fn cg_return_stmt(&mut self, n: NodeId) {
        let vals = match self.ast.nodes[n].kind {
            NodeKind::Return { ref vals, .. } => vals.clone(),
            _ => Vec::new(),
        };
        let target = self.ast.nodes[n].target;
        for i in (0..self.cscopes.len()).rev() {
            if self.cscopes[i].kind == SC_IB && target.is_some() && self.cscopes[i].ibsf == target {
                if !vals.is_empty() {
                    self.gen_exit_value(vals[0], i);
                }
                self.emit_exit_restores(i as i32);
                self.cscopes[i].usedbrk = true;
                let brklbl = self.cscopes[i].brklbl.clone();
                self.l(format!("goto {brklbl};"));
                self.termjump = true;
                return;
            }
            if self.cscopes[i].kind == SC_FN {
                break;
            }
        }
        let cur_sf = self.curspec.map(|sp| self.ast.fnspecs[sp].sf);
        if cur_sf.is_some() && target == cur_sf {
            self.gen_normal_return(&vals);
            return;
        }
        self.gen_from_return(n);
    }

    pub fn cg_break_stmt(&mut self, n: NodeId) {
        let val = if let NodeKind::Break(v) = self.ast.nodes[n].kind {
            v
        } else {
            None
        };
        self.gen_break_path(val);
    }

    pub fn cg_continue_stmt(&mut self, _n: NodeId) {
        let si = (0..self.cscopes.len())
            .rev()
            .find(|&i| self.cscopes[i].kind == SC_LOOP)
            .unwrap();
        self.emit_exit_restores(si as i32);
        self.cscopes[si].usedcnt = true;
        let cntlbl = self.cscopes[si].cntlbl.clone();
        self.l(format!("goto {cntlbl};"));
        self.termjump = true;
    }

    pub fn cg_defer_stmt(&mut self, n: NodeId) {
        self.register_defer(n);
    }

    pub fn cg_assert_stmt(&mut self, n: NodeId) {
        if let NodeKind::AssertStmt { expr, .. } = self.ast.nodes[n].kind {
            let (x, loc_a) = (self.gen_truth(expr), self.loc_args(self.ast.nodes[n].line));
            self.l(format!("if (!({x})) gs_abort(GS_E_ASSERT, {loc_a});"));
        }
    }

    pub fn cg_stmt(&mut self, n: NodeId) {
        match self.ast.nodes[n].kind {
            NodeKind::VarDecl { .. } => self.cg_var_decl_stmt(n),
            NodeKind::Assign { .. } => self.cg_assign_stmt(n),
            NodeKind::IncDec { .. } => self.cg_inc_dec_stmt(n),
            NodeKind::FnDecl { .. } => {}
            NodeKind::While { .. } => self.cg_while_stmt(n),
            NodeKind::ForLoop { .. } => self.cg_for_loop_stmt(n),
            NodeKind::Return { .. } => self.cg_return_stmt(n),
            NodeKind::Break(_) => self.cg_break_stmt(n),
            NodeKind::Continue => self.cg_continue_stmt(n),
            NodeKind::Defer(_) => self.cg_defer_stmt(n),
            NodeKind::AssertStmt { .. } => self.cg_assert_stmt(n),
            NodeKind::StructDecl { .. }
            | NodeKind::EnumDecl { .. }
            | NodeKind::AliasDecl { .. } => {}
            NodeKind::FunVal { .. } | NodeKind::SelfRef => {
                self.fail(self.ast.nodes[n].line, "internal: FunVal/self statement");
            }
            _ => {
                self.gen_any(n, Dst::discard());
            }
        }
    }

    pub(crate) fn cast_int(
        &mut self,
        x: &str,
        st: TypeId,
        tt: TypeId,
        is: IntStorage,
        flat: bool,
        ln: crate::diag::Line,
    ) -> String {
        let (tct, nm, a) = (
            Self::int_ct(is, false),
            self.int_storage_name(is),
            self.loc_args(ln),
        );
        let (rlo, rhi) = self.int_range(is);
        let (lo, hi) = (Self::int_str(rlo), Self::int_str(rhi));
        if self.is_flt_t(st) {
            let f = if self.is_f32_t(Some(st)) { "1" } else { "0" };
            return match (flat, is == IntStorage::U64) {
                (true, _) => format!("({tct})gs_f2iwrap({x})"),
                (_, true) => format!("(uint64_t)GS_F2U({x}, {f}, {a})"),
                _ => format!("({tct})GS_F2I({x}, {f}, {lo}, {hi}, \"{nm}\", {a})"),
            };
        }
        let safe = match self.ast.types[st].kind {
            TypeKind::PrimInt(s) => {
                let (slo, shi) = self.int_range(s);
                slo >= rlo && shi <= rhi
            }
            _ => false,
        };
        if flat || self.t_eq(st, tt) || safe {
            return format!("({tct})({x})");
        }
        if self.is_u64(Some(st)) {
            return match is == IntStorage::U64 {
                true => format!("({x})"),
                false => format!("({tct})GS_RANGE_U({x}, {}ULL, \"{nm}\", {a})", rhi as u64),
            };
        }
        format!("({tct})GS_RANGE((int64_t)({x}), {lo}, {hi}, \"{nm}\", {a})")
    }
}
