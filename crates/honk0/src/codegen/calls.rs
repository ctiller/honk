use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

pub(super) fn get_call_dst(i: usize, d0: &Dst, alldst: Option<&[Dst]>) -> Dst {
    match alldst.and_then(|ds| ds.get(i)) {
        Some(d) => d.clone(),
        None if i == 0 => d0.clone(),
        _ => Dst::discard(),
    }
}

pub(super) fn free_var_arg(ast: &Ast, c: NodeId, fv: VarDefId) -> VarDefId {
    let ci = ast.nodes[c].call_info.as_ref().unwrap();
    for &(b, actual) in &ci.fv_remap {
        if b == fv {
            return actual;
        }
    }
    fv
}

impl<'a> CodeGen<'a> {
    fn is_var_arr(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Array {
                akind: ArrayKind::Var,
                ..
            }
        )
    }

    fn prep_fixed_dst(&mut self, dd: &Dst, rt: TypeId) -> String {
        let ok = !self.needs_result_location(rt) || dd.t.is_some_and(|dt| self.t_eq(rt, dt));
        if dd.k == DstKind::LValue && !self.needs_deref(Some(rt), dd.t) && ok {
            return dd.s.clone();
        }
        let mut tv = self.t();
        self.fixed_local(rt, &mut tv, "", false);
        tv
    }

    pub(super) fn prep_resz_dst(
        &mut self,
        dd: &Dst,
        rt: TypeId,
        ret: &mut String,
    ) -> (String, String) {
        if dd.k == DstKind::Stack && !dd.lenlv.is_empty() {
            (dd.s.clone(), dd.lenlv.clone())
        } else {
            let mut stk = String::new();
            let h = self.rz_temp(rt, &mut stk);
            let len = self.rz_len_lv(rt, &h);
            *ret = h;
            (stk, len)
        }
    }

    pub fn emit_slide_prefix(&mut self, base: &str, ls: IntStorage, stk: &str, lenlv: &str) {
        let (ms, top, tw) = (self.t(), self.top(stk), self.top_w(stk));
        let (metasz, count) = if ls == IntStorage::Varint {
            (
                format!("GS_ULEB_SIZE({base})"),
                format!("GS_ULEB_READ({base})"),
            )
        } else {
            let (isz, ct) = (Self::int_size(ls), Self::int_ct(ls, true));
            (isz.to_string(), format!("(int64_t)*({ct} *){base}"))
        };
        self.l(format!("int64_t {ms} = {metasz};"));
        self.l(format!("{lenlv} = {count};"));
        self.l(format!(
            "memmove({base}, {base} + {ms}, (size_t)({top} - {base} - {ms}));"
        ));
        self.l(format!("{tw} -= {ms};"));
    }

    pub fn emit_call(&mut self, c: NodeId, d0: Dst, alldst: Option<&mut Vec<Dst>>) -> Vec<String> {
        let ci = self.ast.nodes[c].call_info.as_ref().unwrap().clone();
        let is_va = d0.k == DstKind::Stack && !d0.lenlv.is_empty();
        if is_va && d0.t.is_some_and(|t| self.is_var_arr(t)) {
            let vt = if ci.builtin >= 0 {
                d0.t
            } else {
                ci.dispatch.first().and_then(|&s| {
                    let r = *self.ast.fnspecs[s].rets.first()?;
                    self.is_var_arr(r).then_some(r)
                })
            };
            if let Some(vt) = vt {
                let (base, top) = (self.t(), self.top(&d0.s));
                self.l(format!("uint8_t *{base} = {top};"));
                let sub = Dst::stack(&d0.s, Some(vt), "");
                let rets = if ci.builtin >= 0 {
                    self.emit_builtin(c, sub)
                } else {
                    self.emit_dispatch(c, sub, alldst)
                };
                self.emit_slide_prefix(&base, self.len_store(vt), &d0.s, &d0.lenlv);
                return rets;
            }
        }
        match () {
            _ if ci.builtin >= 0 => self.emit_builtin(c, d0),
            _ if ci.fv_body.is_some() => self.emit_fv_call(c, d0),
            _ if !ci.dispatch.is_empty() => self.emit_dispatch(c, d0, alldst),
            _ => {
                let sp = ci.spec.unwrap();
                let is_ext = self.ast.functions[self.ast.fnspecs[sp].sf].is_extern;
                if is_ext {
                    self.emit_extern_call(c, sp)
                } else {
                    self.emit_spec_call(c, sp, d0, alldst)
                }
            }
        }
    }

    pub fn emit_call_into(&mut self, c: NodeId, dsts: &mut Vec<Dst>) {
        let d0 = dsts.first().cloned().unwrap_or_default();
        let rets = self.emit_call(c, d0, Some(dsts));
        let ci = self.ast.nodes[c].call_info.as_ref().unwrap().clone();
        let (rts, ln) = (&ci.ret_types, self.ast.nodes[c].line);
        for (i, d) in dsts.iter().enumerate().take(rets.len()) {
            if d.k != DstKind::LValue || rets[i].is_empty() {
                continue;
            }
            if self.needs_deref(Some(rts[i]), d.t) {
                let dt = d.t.unwrap();
                let loc = Loc::val(rts[i], rets[i].clone());
                let loaded = self.load_loc(loc, dt, ln);
                self.l(format!("{} = {loaded};", d.s));
            } else if rets[i] != d.s {
                self.l(format!("{} = {};", d.s, rets[i]));
            }
        }
    }

    pub fn call_arg_nodes(&self, c: NodeId, nparams: usize) -> Vec<NodeId> {
        let mut an = self.ast.arg_nodes(c);
        an.truncate(nparams);
        an
    }

    pub fn emit_arg(
        &mut self,
        sp: FnSpecId,
        i: usize,
        node: NodeId,
        args: &mut Vec<String>,
        later: bool,
    ) {
        let pt = self.ast.fnspecs[sp].arg_types[i];
        if self.is_resz(pt) {
            let mut stk = String::new();
            let h = self.rz_temp(pt, &mut stk);
            let lenlv = self.rz_len_lv(pt, &h);
            self.gen_construct(node, &stk, Some(pt), &lenlv);
            return args.extend([h, stk]);
        }
        if self.is_bytes_t(pt) {
            let mut stk = String::new();
            let base = self.bytes_temp(&mut stk);
            self.gen_construct(node, &stk, Some(pt), "");
            return args.push(base);
        }
        if self.is_rel_ref(pt) {
            let (t, ct, gx) = (self.t(), self.ct(pt, true), self.gen_x(node));
            let (ln, rv) = (self.ast.nodes[node].line, self.rel_value(node));
            self.l(format!("{ct} {t};"));
            self.emit_rel_store_at(&format!("(uint8_t *)&{t}"), pt, &gx, ln, true, rv);
            return args.push(t);
        }
        let x = self.gen_xd(node, pt);
        let is_split = self.splitroots.contains(&self.ast.fnspecs[sp].params[i]);
        let named = is_split && !Self::named_root_desc(&x).is_empty();
        let c_named = self.has_stmts(node) && !Self::is_cname(&x);
        let snap = !named && (later || self.is_large_fixed(pt) || c_named);
        let val = if snap { self.snapshot(pt, &x) } else { x };
        if self.is_large_fixed(pt) {
            args.push(format!("&{val}"));
        } else if is_split {
            self.push_root_members(args, pt, val);
        } else {
            self.push_arg(args, pt, &val);
        }
    }

    pub fn emit_fv_arg(&mut self, fv: VarDefId, args: &mut Vec<String>) {
        let (name, ty) = (self.v_name(fv), self.ast.vardefs[fv].ty.expect("fv.ty"));
        let ours = self.ast.vardefs[fv].owner_spec == self.curspec;
        let ptr = self.fvptr.contains(&fv);
        let ref_name = if ptr {
            name.clone()
        } else {
            format!("&{name}")
        };
        if self.is_resz(ty) {
            let stk = if ours {
                self.vstk[&fv].clone()
            } else {
                format!("{name}_stk")
            };
            args.extend([ref_name, stk]);
        } else if self.is_bytes_t(ty) {
            args.push(name);
        } else {
            args.push(ref_name);
        }
    }

    pub fn bytes_result_base(&mut self, dd: &Dst, stk: &mut String) -> String {
        if dd.k == DstKind::Stack {
            *stk = dd.s.clone();
        } else {
            self.bytes_temp(stk);
        }
        let (base, top) = (self.t(), self.top(stk));
        self.l(format!("uint8_t *{base} = {top};"));
        base
    }

    pub fn emit_spec_call(
        &mut self,
        c: NodeId,
        sp: FnSpecId,
        d0: Dst,
        alldst: Option<&mut Vec<Dst>>,
    ) -> Vec<String> {
        let ki = self.sinfo[&sp].clone();
        let an = self.call_arg_nodes(c, self.ast.fnspecs[sp].params.len());
        let mut ername = String::new();
        let (mut repbase, mut repcnt) = (String::new(), String::new());
        let mut reprefix = Dst::default();
        let mut unprefix = None;
        let mut args = Vec::new();
        let mut later = vec![false; an.len() + 1];
        for i in (0..an.len()).rev() {
            later[i] = later[i + 1] || self.has_stmts(an[i]);
        }
        for i in 0..an.len() {
            self.emit_arg(sp, i, an[i], &mut args, later[i + 1]);
        }
        for &fv in &ki.freevars {
            let actual = free_var_arg(self.ast, c, fv);
            self.emit_fv_arg(actual, &mut args);
        }
        let member = self
            .curspec
            .is_some_and(|s| self.tc.member.contains_key(&s));
        // (A hop passes the frame's own destinations on: the call must be
        // given them unchanged.)
        let (mut hop, nvals) = (
            self.tc.hops.contains(&c) && member && !self.emiter,
            args.len(),
        );
        let sp_rets = self.ast.fnspecs[sp].rets.clone();
        let mut retex = vec![String::new(); sp_rets.len()];
        let alldst_ref = alldst.as_deref().map(|v| v.as_slice());
        for (i, &rt) in sp_rets.iter().enumerate() {
            let dd = get_call_dst(i, &d0, alldst_ref);
            let is_s0 = i == 0 && dd.k == DstKind::Stack;
            let own = dd.k == DstKind::Stack && dd.s == format!("gs_dst{i}");
            if self.is_resz(rt) {
                hop &= own && dd.lenlv == format!("(*gs_rl{i})");
                let (stk, len) = self.prep_resz_dst(&dd, rt, &mut retex[i]);
                args.extend([stk, format!("&{len}")]);
            } else if is_s0 && !dd.lenlv.is_empty() && self.is_var_arr(rt) {
                hop = false;
                let er = self.ensure_er(sp);
                if er.is_empty() {
                    // No elements-only variant (a `return … from` target):
                    // the callee writes its `T[]` image, whose length prefix
                    // the call strips afterwards.
                    let (b, top) = (self.t(), self.top(&dd.s));
                    self.l(format!("uint8_t *{b} = {top};"));
                    args.push(dd.s.clone());
                    unprefix = Some((dd.clone(), b));
                } else {
                    args.extend([dd.s.clone(), format!("&{}", dd.lenlv)]);
                    ername = er;
                }
            } else if is_s0 && self.needs_reprefix(&dd, rt) {
                hop = false;
                let (rpb, er, top) = (self.t(), self.ensure_er(sp), self.top(&dd.s));
                self.l(format!("uint8_t *{rpb} = {top};"));
                if er.is_empty() {
                    args.push(dd.s.clone());
                } else {
                    let (pb, rpc) = (Self::prefix_bytes(self.len_store(dd.t.unwrap())), self.t());
                    self.l(format!("int64_t {rpc} = 0;"));
                    self.bump(&dd.s, &pb.to_string());
                    args.extend([dd.s.clone(), format!("&{rpc}")]);
                    ername = er;
                    repcnt = rpc;
                }
                retex[i] = rpb.clone();
                (reprefix, repbase) = (dd, rpb);
            } else if self.is_bytes_t(rt) {
                hop &= own && dd.lenlv.is_empty();
                let mut stk = String::new();
                retex[i] = self.bytes_result_base(&dd, &mut stk);
                args.push(stk);
            } else if i as i32 != ki.cret {
                let v = self.prep_fixed_dst(&dd, rt);
                args.push(format!("&{v}"));
                retex[i] = v;
            }
        }
        let ln = self.ast.nodes[c].line;
        if hop {
            args.truncate(nvals);
            for (i, d) in self.emit_hop(sp, args, ln) {
                retex[i] = d;
            }
            return retex;
        }
        if ki.needssp {
            self.note_stack_call(Some(sp), ln);
            args.push(self.sp_top());
        }
        if ki.located {
            args.push(self.caller_loc(ln));
        }
        self.cycle_stack_check(sp);
        let argstr = args.join(", ");
        let callee = if ername.is_empty() {
            ki.cname.clone()
        } else {
            ername
        };
        let reach = self.sync_reach(Some(sp), &args, &an);
        self.mark_flush(&reach);
        if ki.cret >= 0 {
            let (r0, ct) = (self.t(), self.ct(sp_rets[ki.cret as usize], true));
            self.l(format!("{ct} {r0} = {callee}({argstr});"));
            retex[ki.cret as usize] = r0;
        } else {
            self.l(format!("{callee}({argstr});"));
        }
        self.mark_reload(&reach);
        if ki.hasrf {
            self.emit_rf_check(sp);
        }
        if !repbase.is_empty() {
            self.emit_reprefix(sp, &reprefix, &repbase, &repcnt);
        }
        if let Some((dd, base)) = unprefix {
            self.emit_unprefix(sp, &dd, &base);
        }
        retex
    }

    /// Turns the `T[]` image a call wrote at `base` on `dd`'s stack into the
    /// elements of resizable destination `dd`, setting its length.
    fn emit_unprefix(&mut self, sp: FnSpecId, dd: &Dst, base: &str) {
        let srcls = self.len_store(self.ast.fnspecs[sp].rets[0]);
        let (count, oms) = (self.t(), self.t());
        if srcls == IntStorage::Varint {
            self.l(format!(
                "int64_t {count} = GS_ULEB_READ({base});\nint64_t {oms} = GS_ULEB_SIZE({base});"
            ));
        } else {
            let (ct, sz) = (Self::int_ct(srcls, true), Self::int_size(srcls));
            self.l(format!(
                "int64_t {count} = (int64_t)*({ct} *){base};\nint64_t {oms} = {sz};"
            ));
        }
        let (top, tw) = (self.top(&dd.s), self.top_w(&dd.s));
        self.l(format!(
            "memmove({base}, {base} + {oms}, (size_t)({top} - {base} - {oms}));\n{tw} -= {oms};\n{} = {count};",
            dd.lenlv
        ));
    }

    pub fn needs_reprefix(&self, d: &Dst, rt: TypeId) -> bool {
        let ok = d.k == DstKind::Stack && d.lenlv.is_empty() && self.is_var_arr(rt);
        ok && d
            .t
            .is_some_and(|dt| self.is_var_arr(dt) && self.len_store(dt) != self.len_store(rt))
    }

    pub fn emit_reprefix(&mut self, sp: FnSpecId, dd: &Dst, base: &str, cnt: &str) {
        let ls = self.len_store(dd.t.unwrap());
        if !cnt.is_empty() {
            let pb = Self::prefix_bytes(ls);
            return self.emit_prefix_patch(base, ls, &dd.s, cnt, &format!("{base} + {pb}"));
        }
        let srcls = self.len_store(self.ast.fnspecs[sp].rets[0]);
        let (count, oms, ms) = (self.t(), self.t(), self.t());
        if srcls == IntStorage::Varint {
            self.l(format!("int64_t {count} = GS_ULEB_READ({base});"));
            self.l(format!("int64_t {oms} = GS_ULEB_SIZE({base});"));
        } else {
            let (s_ct, s_isz) = (Self::int_ct(srcls, true), Self::int_size(srcls));
            self.l(format!("int64_t {count} = (int64_t)*({s_ct} *){base};"));
            self.l(format!("int64_t {oms} = {s_isz};"));
        }
        self.emit_len_check(ls, &count);
        let (d_ct, d_isz) = (Self::int_ct(ls, true), Self::int_size(ls));
        let writepref = if ls == IntStorage::Varint {
            let tmp = self.t();
            self.l(format!("uint8_t {tmp}[10];"));
            self.l(format!(
                "int64_t {ms} = gs_uleb_write({tmp}, (uint64_t){count});"
            ));
            format!("GS_MEMCPY({base}, {tmp}, (size_t){ms});")
        } else {
            self.l(format!("int64_t {ms} = {d_isz};"));
            format!("*({d_ct} *){base} = ({d_ct}){count};")
        };
        let (top, tw) = (self.top(&dd.s), self.top_w(&dd.s));
        self.l(format!(
            "memmove({base} + {ms}, {base} + {oms}, (size_t)({top} - {base} - {oms}));"
        ));
        self.l(writepref);
        self.l(format!("{tw} += {ms} - {oms};"));
    }

    pub fn emit_rf_check(&mut self, callee: FnSpecId) {
        if self.norfcheck {
            return;
        }
        self.l("if (gs_rf) {");
        self.ind += 1;
        let caught = self
            .curspec
            .filter(|&c| self.ast.fnspecs[callee].needs.contains(&c));
        if let Some(cur) = caught {
            let (tid, cret) = (self.fromids[&cur], self.cur_info().expect("curinfo").cret);
            self.ensure_from_channels(cur);
            self.l(format!("if (gs_rf == {tid}) {{"));
            self.ind += 1;
            self.l("gs_rf = 0;");
            let mut retv = String::new();
            let cur_rets = self.ast.fnspecs[cur].rets.clone();
            for (i, &rt) in cur_rets.iter().enumerate() {
                if self.needs_result_location(rt) {
                    continue;
                }
                let lret = format!("gs_lret_{tid}_{i}");
                if self.is_bytes_t(rt) {
                    let (dst, top0, fv) = (
                        format!("gs_dst{i}"),
                        self.dst_top0(i),
                        format!("gs_fval_{tid}_{i}"),
                    );
                    self.land_value(&dst, &top0, &fv, rt, &lret);
                }
                if self.is_resz(rt) {
                    self.l(format!("*gs_rl{i} = {lret};"));
                } else if !self.is_bytes_t(rt) {
                    if i as i32 == cret {
                        retv = lret;
                    } else {
                        self.l(format!("*gs_r{i} = {lret};"));
                    }
                }
            }
            self.epilogue(&retv);
            self.ind -= 1;
            self.l("} else {");
            self.ind += 1;
        }
        if self.cur_info().is_some_and(|ci| ci.hasrf) {
            self.propagate_return("");
        } else {
            self.l("gs_panic(\"unexpected long-distance return\");");
        }
        if caught.is_some() {
            self.ind -= 1;
            self.l("}");
        }
        self.ind -= 1;
        self.l("}");
        self.termjump = false;
    }

    pub fn emit_fv_call(&mut self, c: NodeId, d0: Dst) -> Vec<String> {
        let ci = self.ast.nodes[c].call_info.as_ref().unwrap().clone();
        let fv_body = ci.fv_body.expect("fv_body");
        let et = self.ast.nodes[fv_body].expr_type.unwrap();
        let wantsval = !self.is_void_t(Some(et));
        let want = d0.t.or(self.ast.nodes[c].expr_type).expect("want type");
        let tk = &self.ast.types[want].kind;
        let is_seq = matches!(tk, TypeKind::Array { .. } | TypeKind::Slice { .. });
        let can_adapt = self.is_fix(want) || d0.k == DstKind::Stack;
        let adapt = wantsval && is_seq && !self.t_eq(want, et) && can_adapt;
        let (mut rv, mut stk, mut d) = (String::new(), String::new(), d0.clone());
        if wantsval {
            if !self.is_bytes_t(et) && (adapt || d0.k != DstKind::LValue) {
                rv = self.t();
                self.fixed_local(et, &mut rv, "", false);
                d = Dst::lvalue(&rv, Some(et));
            } else if self.is_resz(et) && (adapt || d0.k != DstKind::Stack) {
                rv = self.rz_temp(et, &mut stk);
                let len = self.rz_len_lv(et, &rv);
                d = Dst::stack(&stk, Some(et), len);
            } else if self.is_bytes_t(et) && (adapt || d0.k != DstKind::Stack) {
                rv = self.bytes_temp(&mut stk);
                d = Dst::stack(&stk, Some(et), "");
            } else if d0.k == DstKind::LValue {
                rv = d0.s.clone();
            }
        }
        self.push_sc(SC_PLAIN);
        self.l("{");
        self.ind += 1;
        let call_args = match &self.ast.nodes[c].kind {
            NodeKind::Call { args, .. } => args.clone(),
            _ => Vec::new(),
        };
        for (i, &p) in ci.fv_params.iter().enumerate() {
            self.bind_local(p, call_args.get(i).copied(), false);
        }
        let (stmts, tail) = match &self.ast.nodes[fv_body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => unreachable!(),
        };
        for st in stmts {
            self.gen_stmt(st);
        }
        if let Some(tail) = tail {
            self.gen_any(tail, if wantsval { d } else { Dst::discard() });
        }
        self.pop_sc();
        self.ind -= 1;
        self.l("}");
        self.termjump = false;
        if !wantsval {
            return Vec::new();
        }
        if adapt {
            let lv = if self.is_resz(et) {
                self.rz_temp_loc(et, &rv, &stk)
            } else if self.is_bytes_t(et) {
                self.bytes_loc(&rv, et, &Loc::default())
            } else {
                Loc::val(et, rv.clone())
            };
            let ln = self.ast.nodes[c].line;
            if d0.k == DstKind::Stack {
                if self.is_fix(want) {
                    let val = self.load_loc(lv, want, ln);
                    self.emit_val_store(&d0.s, want, &val);
                } else {
                    self.construct_from_loc(lv, want, &d0.s, &d0.lenlv, ln);
                }
                return Vec::new();
            }
            rv = self.load_loc(lv, want, ln);
            if d0.k == DstKind::LValue {
                self.l(format!("{} = {rv};", d0.s));
                rv = d0.s.clone();
            }
        }
        if rv.is_empty() { vec![] } else { vec![rv] }
    }
}
