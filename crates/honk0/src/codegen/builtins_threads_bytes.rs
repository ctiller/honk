use std::fmt::Write;

use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;
use super::unused::mark_unused_params;

impl<'a> CodeGen<'a> {
    pub fn emit_rz_image(&mut self, mut src: Loc, t: TypeId, stk: &str, ln: Line) {
        if self.is_frame_obj(t) {
            if !src.val {
                src = self.fo_view(&src);
            }
            let th = self.fo_tail_hdr(t, &src.s);
            self.emit_val_store(
                stk,
                self.ast.int_types[IntStorage::I64 as usize],
                &format!("{th}.len"),
            );
            let pre = self.fo_prefix_size(t);
            let top = self.top(stk);
            self.l(format!("GS_MEMCPY({top}, &{}, {pre});", src.s));
            self.bump(stk, &pre.to_string());
            let tail_sub = self.fo_tail_arr(t);
            let elem = self.ast.types[tail_sub].array_sub().expect("an array");
            self.emit_copy_elems(stk, elem, &format!("{th}.base"), &format!("{th}.len"));
            return;
        }
        let cntp = self.t();
        let top = self.top(stk);
        self.l(format!("gs_i64 *{cntp} = (gs_i64 *){top};"));
        let lenv = self.t();
        self.l(format!("int64_t {lenv};"));
        self.emit_val_store(stk, self.ast.int_types[IntStorage::I64 as usize], "0");
        self.emit_rz_copy(src, t, stk, &lenv, ln);
        self.l(format!("*{cntp} = {lenv};"));
    }

    pub fn emit_thread_spawn(&mut self, c: NodeId, an: &[NodeId]) -> Vec<String> {
        self.usesthreads = true;
        let sp = self.ast.nodes[c]
            .call_info
            .as_ref()
            .unwrap()
            .spec
            .expect("spec missing");
        let thunk = self.ensure_thread_thunk(sp);
        let mut stk = String::new();
        let base = self.bytes_temp(&mut stk);
        let arg_types = self.ast.fnspecs[sp].arg_types.clone();
        for (i, &pt) in arg_types.iter().enumerate() {
            if !self.is_resz(pt) {
                self.gen_construct(an[1 + i], &stk, Some(pt), "");
                continue;
            }
            let szp = self.t();
            let top = self.top(&stk);
            self.l(format!("gs_i64 *{szp} = (gs_i64 *){top};"));
            self.bump(&stk, "8");
            let cntp = self.t();
            let top = self.top(&stk);
            self.l(format!("gs_i64 *{cntp} = (gs_i64 *){top};"));
            self.emit_val_store(&stk, self.ast.int_types[IntStorage::I64 as usize], "0");
            if self.is_frame_obj(pt) {
                let pre = self.fo_prefix_size(pt);
                let (pp, h) = (self.t(), self.t());
                let top = self.top(&stk);
                self.l(format!("uint8_t *{pp} = {top};"));
                self.bump(&stk, &pre.to_string());
                let ct = self.ct(pt, true);
                self.l(format!("{ct} {h};"));
                self.gen_construct(an[1 + i], &stk, Some(pt), &h);
                let tail_hdr = self.fo_tail_hdr(pt, &h);
                self.l(format!(
                    "*{cntp} = {tail_hdr}.len;\nGS_MEMCPY({pp}, &{h}, {pre});"
                ));
            } else {
                self.gen_construct(an[1 + i], &stk, Some(pt), &format!("(*{cntp})"));
            }
            let top = self.top(&stk);
            self.l(format!("*{szp} = {top} - (uint8_t *)({szp} + 1);"));
        }
        let id = self.t();
        let top = self.top(&stk);
        let bkind_id = self.ast.nodes[c].call_info.as_ref().unwrap().builtin;
        let cont = if bkind_id == BuiltinKind::ThreadSpawnContained as i32 {
            "1"
        } else {
            "0"
        };
        self.l(format!(
            "int64_t {id} = gs_thread_spawn({thunk}, {base}, {top} - {base}, {cont});"
        ));
        vec![id]
    }

    pub fn ensure_thread_thunk(&mut self, sp: FnSpecId) -> String {
        if let Some(name) = self.thunks.get(&sp) {
            return name.clone();
        }
        let sf = self.ast.fnspecs[sp].sf;
        let fn_decl = &self.ast.functions[sf];
        let name = self.unique(format!(
            "gs_tmain_{}",
            Self::sanitize_ns(&fn_decl.ns, &fn_decl.name)
        ));
        self.thunks.insert(sp, name.clone());
        let _ = writeln!(self.protos, "static void {name}(uint8_t *p);");
        name
    }

    pub fn emit_thread_thunk(&mut self, sp: FnSpecId, stacks: i64) {
        let name = self.thunks[&sp].clone();
        let ki = self.sinfo.get(&sp).cloned().unwrap_or_default();
        let mut b = String::new();
        let _ = writeln!(
            b,
            "static void {name}(uint8_t *p) {{\n    gs_stack_block({stacks});"
        );
        let mut args = Vec::new();
        let mut regions = 0;
        let arg_types = self.ast.fnspecs[sp].arg_types.clone();
        for (i, &pt) in arg_types.iter().enumerate() {
            if self.is_resz(pt) {
                self.emit_core_types();
                let a = format!("a{i}");
                let stk = format!("{a}_stk");
                regions += 1;
                let rz_ct = self.rz_ct(pt);
                let _ = writeln!(
                    b,
                    "    gs_stack {stk}; gs_stack_init(&{stk});\n    {rz_ct} {a};\n    {{\n        int64_t sz = *(gs_i64 *)p; p += 8;"
                );
                let pre = if self.is_frame_obj(pt) {
                    self.fo_prefix_size(pt).to_string()
                } else {
                    "0".to_string()
                };
                let hdr = if self.is_frame_obj(pt) {
                    self.fo_tail_hdr(pt, &a)
                } else {
                    a.clone()
                };
                if self.is_frame_obj(pt) {
                    let _ = writeln!(b, "        GS_MEMCPY(&{a}, p + 8, {pre});");
                }
                let _ = writeln!(
                    b,
                    "        {hdr}.base = {stk}.top;\n        {hdr}.len = *(gs_i64 *)p;\n        GS_MEMCPY({stk}.top, p + 8 + {pre}, (size_t)(sz - 8 - {pre}));\n        {stk}.top += sz - 8 - {pre}; p += sz;\n    }}"
                );
                args.push(a);
                args.push(format!("&{stk}"));
            } else if self.is_bytes_t(pt) {
                let _ = writeln!(b, "    uint8_t *a{i} = p;");
                let szx = self.size_x(pt, &format!("a{i}"));
                let _ = writeln!(b, "    p += {szx};");
                args.push(format!("a{i}"));
            } else if self.is_large_fixed(pt) {
                let ct = self.ct(pt, true);
                let fsz = self.fixed_size(pt);
                let _ = writeln!(b, "    {ct} *a{i} = ({ct} *)p; p += {fsz};");
                args.push(format!("a{i}"));
            } else if self.fixed_size(pt) == 0 {
                let ct = self.ct(pt, true);
                let _ = writeln!(b, "    {ct} a{i} = {{0}};");
                args.push(format!("a{i}"));
            } else {
                let ct = self.ct(pt, true);
                let fsz = self.fixed_size(pt);
                let _ = writeln!(b, "    {ct} a{i} = *({ct} *)p; p += {fsz};");
                self.push_arg(&mut args, pt, &format!("a{i}"));
            }
        }
        if ki.needssp {
            args.push("0".to_string());
        }
        let argstr = args.join(", ");
        let _ = writeln!(b, "    {}({argstr});\n}}\n", ki.cname);
        let param = mark_unused_params("uint8_t *p", &b[b.find('\n').unwrap_or(0)..]);
        let b = b.replacen("(uint8_t *p)", &format!("({param})"), 1);
        self.code.push_str(&b);
        self.thunkregions.insert(sp, regions);
    }

    pub fn emit_le_check(&mut self, ln: Line) {
        self.emit_core_types();
        let largs = self.loc_args(ln);
        self.l(format!("if (!gs_is_le()) gs_abort(GS_E_ENDIAN, {largs});"));
    }

    pub fn payload_of(&mut self, n: NodeId) -> (String, String) {
        let nt = self.ast.nodes[n].expr_type.unwrap();
        let rt = match self.ast.types[nt].kind {
            TypeKind::Ref { sub, .. } => sub,
            _ => nt,
        };
        let elem = match self.ast.types[rt].kind {
            TypeKind::Slice { sub, .. } | TypeKind::Array { sub, .. } => sub,
            _ => unreachable!(),
        };
        let se = if matches!(self.ast.types[rt].kind, TypeKind::Array { .. })
            || matches!(self.ast.types[nt].kind, TypeKind::Ref { .. })
        {
            let rlv = self.recv_loc(n);
            let v = self.array_view(&rlv);
            let cnt = self.t();
            self.l(format!("int64_t {cnt} = {};", v.len));
            SrcElems {
                elems: v.elems,
                n: cnt,
            }
        } else {
            self.gen_src_elems(n)
        };
        let src = self.t();
        self.l(format!(
            "const uint8_t *{src} = (const uint8_t *)({});",
            se.elems
        ));
        let sz = self.t();
        if self.is_fix(elem) {
            let fsz = self.fixed_size(elem);
            self.l(format!("int64_t {sz} = ({}) * {fsz};", se.n));
        } else {
            let i = self.t();
            let sfn = self.size_fn(elem);
            self.l(format!("int64_t {sz} = 0;\nfor (int64_t {i} = 0; {i} < ({}); {i}++) {sz} += {sfn}({src} + {sz});", se.n));
        }
        (src, sz)
    }

    pub fn append_bytes(&mut self, lv: &Loc, src: &str, n: &str, ln: Line) {
        let v = self.array_view(lv);
        let akind = self.array_kind(lv.t.unwrap());
        let copy_fn = Self::copy_fn();
        if akind == ArrayKind::Limited {
            let (ol, largs, cap) = (self.t(), self.loc_args(ln), self.limited_cap(lv));
            let eaddr = self.elem_addr(&v, &ol);
            self.l(format!(
                "int64_t {ol} = {};\nif ({ol} + {n} > {cap}) gs_checkfail(3, {ol} + {n}, {cap}, 0, GS_E_CAPACITY, {largs});",
                v.len
            ));
            self.l(format!("{copy_fn}({eaddr}, {src}, (size_t){n});"));
            let lencast = self.len_cast(lv);
            self.l(format!("{} = ({lencast})({ol} + {n});", v.lenlv));
            return;
        }
        let top = self.top(&lv.stk);
        self.l(format!("{copy_fn}({top}, {src}, (size_t){n});"));
        self.bump(&lv.stk, n);
        self.l(format!("{} += {n};", v.lenlv));
    }

    pub fn open_rz_dest(&mut self, t: TypeId, d0: Dst, ln: Line, what: &str) -> RzDest {
        self.emit_core_types();
        let mut rd = RzDest::default();
        let resz = self.is_resz(t);
        rd.stk = d0.s;
        rd.lenlv = d0.lenlv;
        if d0.k != DstKind::Stack {
            if resz {
                rd.hdr = self.rz_temp(t, &mut rd.stk);
                rd.lenlv = self.rz_len_lv(t, &rd.hdr);
            } else {
                rd.hdr = self.bytes_temp(&mut rd.stk);
            }
        }
        if rd.lenlv.is_empty() {
            let at = if d0.t.is_some_and(|dt| {
                matches!(
                    self.ast.types[dt].kind,
                    TypeKind::Array {
                        akind: ArrayKind::Var,
                        ..
                    }
                )
            }) {
                d0.t
            } else if resz {
                None
            } else {
                Some(t)
            };
            let Some(at) = at else {
                self.fail(
                    ln,
                    format!("{what}() needs a resizable or variable-array destination"),
                );
            };
            rd.ls = self.len_store(at);
            rd.pref = self.t();
            let top = self.top(&rd.stk);
            let pbytes = Self::prefix_bytes(rd.ls);
            self.l(format!("uint8_t *{} = {top};", rd.pref));
            self.bump(&rd.stk, &pbytes.to_string());
        }
        rd.elems = self.t();
        let top = self.top(&rd.stk);
        self.l(format!("uint8_t *{} = {top};", rd.elems));
        rd
    }

    pub fn close_rz_dest(&mut self, rd: &mut RzDest, count: &str) {
        if !rd.pref.is_empty() {
            let pref = rd.pref.clone();
            let stk = rd.stk.clone();
            let elems = rd.elems.clone();
            self.emit_prefix_patch(&pref, rd.ls, &stk, count, &elems);
        } else {
            self.l(format!("{} = {count};", rd.lenlv));
        }
    }

    pub fn emit_bytes_of(&mut self, c: NodeId, an: &[NodeId], ln: Line) -> Vec<String> {
        self.emit_le_check(ln);
        let (src, sz) = self.payload_of(an[0]);
        let s = self.t();
        let ret_t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
        let ct = self.ct(ret_t, true);
        self.l(format!("{ct} {s} = {{ (uint8_t *){src}, {sz} }};"));
        vec![s]
    }

    pub fn emit_to_bytes(&mut self, an: &[NodeId], d0: Dst, ln: Line) -> Vec<String> {
        self.emit_le_check(ln);
        let (src, sz) = self.payload_of(an[0]);
        let (pfx, pn) = (self.t(), self.t());
        self.l(format!(
            "uint8_t {pfx}[10];\nint64_t {pn} = gs_uleb_write({pfx}, (uint64_t){sz});"
        ));
        if an.len() > 1 {
            let out = self.recv_loc(an[1]);
            self.append_bytes(&out, &pfx, &pn, ln);
            self.append_bytes(&out, &src, &sz, ln);
            return vec![];
        }
        let u8_t = self.grow_u8();
        let mut rd = self.open_rz_dest(u8_t, d0, ln, "to_bytes");
        let top = self.top(&rd.stk);
        let copy_fn = Self::copy_fn();
        self.l(format!("GS_MEMCPY({top}, {pfx}, (size_t){pn});"));
        self.bump(&rd.stk, &pn);
        let top = self.top(&rd.stk);
        self.l(format!("{copy_fn}({top}, {src}, (size_t){sz});"));
        self.bump(&rd.stk, &sz);
        let tot = self.t();
        self.l(format!("int64_t {tot} = {pn} + {sz};"));
        self.close_rz_dest(&mut rd, &tot);
        if rd.hdr.is_empty() {
            vec![]
        } else {
            vec![rd.hdr]
        }
    }

    pub fn emit_from_bytes(&mut self, c: NodeId, an: &[NodeId], d0: Dst, ln: Line) -> Vec<String> {
        self.emit_le_check(ln);
        let t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
        let elem = self.ast.types[t].array_sub().expect("an array");
        let sl = self.gen_pure(an[0]);
        let vf = self.verify_fn(elem);
        let (pay, pn, ok, uv, kv) = (self.t(), self.t(), self.t(), self.t(), self.t());
        self.l(format!(
            "const uint8_t *{pay} = {sl}.data;\nint64_t {pn} = 0;\nuint8_t {ok} = 0;\nuint64_t {uv} = 0;\nint64_t {kv} = gs_uleb_check({sl}.data, {sl}.data + {sl}.len, &{uv});"
        ));
        self.l(format!(
            "if ({kv} > 0 && {uv} <= (uint64_t)INT64_MAX && (int64_t){uv} == {sl}.len - {kv}) {{"
        ));
        self.ind += 1;
        self.l(format!("{pay} += {kv}; {pn} = (int64_t){uv}; {ok} = 1;"));
        self.ind -= 1;
        self.l("}");
        let mut bm = "NULL".to_string();
        if !self.is_fix(elem) && self.has_rel_ref_any(elem) {
            let mut bstk = String::new();
            bm = self.bytes_temp(&mut bstk);
            let bn = self.t();
            self.l(format!("int64_t {bn} = ({pn} + 7) / 8;\nif ({bn} > GS_BM_MAX) {{ {bn} = 0; {ok} = 0; }}\nGS_MEMZERO({bm}, (size_t){bn});"));
            self.bump(&bstk, &bn);
        }
        let cnt = self.t();
        let mut seen = std::collections::HashSet::new();
        let mut reach = String::new();
        crate::clone::walk::named_arrays_in(self.ast, Some(elem), &mut seen, &mut |a, _| {
            if let Some(stk) = self.gstks.get(&a) {
                reach.push_str(stk);
                reach.push('\x01');
            }
        });
        if !reach.is_empty() {
            let flush_arg = if self.reftops || self.topdst || self.topcap {
                "*"
            } else {
                &reach
            };
            self.mark_flush(flush_arg);
        }
        self.l(format!(
            "int64_t {cnt} = {ok} ? {vf}({pay}, {pn}, {bm}) : -1;\n{ok} = {cnt} >= 0;"
        ));
        let mut rd = self.open_rz_dest(t, d0, ln, "from_bytes");
        self.l(format!("if ({ok}) {{"));
        self.ind += 1;
        let top = self.top(&rd.stk);
        self.l(format!("GS_MEMCPY({top}, {pay}, (size_t){pn});"));
        self.bump(&rd.stk, &pn);
        self.ind -= 1;
        self.l("}");
        self.close_rz_dest(&mut rd, &format!("({ok} ? {cnt} : 0)"));
        vec![rd.hdr, ok]
    }

    fn fmt_is_ref_or_bytes(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::Ref { .. } | TypeKind::Array { .. } | TypeKind::Slice { .. }
        )
    }

    fn fmt_is_prim_scalar(&self, t: TypeId) -> bool {
        matches!(
            self.ast.types[t].kind,
            TypeKind::PrimInt { .. }
                | TypeKind::PrimFloat { .. }
                | TypeKind::PrimBool
                | TypeKind::Void
        )
    }

    fn fmt_piece_may_exit(&self, a: NodeId, c: NodeId) -> bool {
        let ty = self.ast.nodes[a].expr_type.unwrap();
        if !self.simple_text(self.fmt_context(c, a), ty) {
            return true;
        }
        let mut stk = vec![a];
        while let Some(k) = stk.pop() {
            match &self.ast.nodes[k].kind {
                NodeKind::IntLit { .. }
                | NodeKind::FltLit { .. }
                | NodeKind::BoolLit(_)
                | NodeKind::StrLit { .. }
                | NodeKind::NullLit
                | NodeKind::Ident { .. }
                | NodeKind::Dot { .. } => {
                    crate::clone::walk::run_children(self.ast, k, |ch| stk.push(ch));
                }
                _ => return true,
            }
        }
        false
    }

    pub fn fmt_later_reads_recv(&self, recv: NodeId, an: &[NodeId], from_i: usize) -> bool {
        let mut r = recv;
        loop {
            match &self.ast.nodes[r].kind {
                NodeKind::Unary {
                    op: crate::token::TType::BitAnd,
                    expr,
                } => r = *expr,
                NodeKind::Dot { obj, .. } if self.ast.nodes[r].is_field() => r = *obj,
                _ => break,
            }
        }
        let rd = if matches!(self.ast.nodes[r].kind, NodeKind::Ident { .. }) {
            self.ast.nodes[r].vdef
        } else {
            None
        };
        let mut stk: Vec<NodeId> = an[from_i..].to_vec();
        while let Some(k) = stk.pop() {
            if rd.is_some() && self.ast.nodes[k].vdef == rd {
                return true;
            }
            match &self.ast.nodes[k].kind {
                NodeKind::Ident { .. } => {
                    if self.ast.nodes[k]
                        .expr_type
                        .is_some_and(|t| self.fmt_is_ref_or_bytes(t))
                    {
                        return true;
                    }
                    if rd.is_none()
                        && self.ast.nodes[k]
                            .expr_type
                            .is_some_and(|t| !self.fmt_is_prim_scalar(t))
                    {
                        return true;
                    }
                }
                NodeKind::Call { .. } => {
                    if rd.is_none() {
                        return true;
                    }
                    let d = rd.unwrap();
                    let ci = self.ast.nodes[k].call_info.as_ref();
                    if let Some(sp) = ci.and_then(|c| c.spec) {
                        let sf = &self.ast.functions[self.ast.fnspecs[sp].sf];
                        let sinfo = self.sinfo.get(&sp);
                        let is_glob = self.ast.vardefs[d].is_global;
                        if sf.is_nested
                            || sf.is_extern
                            || sinfo.is_some_and(|si| si.readsalltops || !si.freevars.is_empty())
                            || (is_glob && sinfo.is_some_and(|si| !si.globals.is_empty()))
                            || self.ast.arg_nodes(k).iter().any(|&a| {
                                self.ast.nodes[a]
                                    .expr_type
                                    .is_some_and(|t| !self.fmt_is_prim_scalar(t))
                            })
                        {
                            return true;
                        }
                    } else if !ci.is_some_and(|c| c.builtin >= 0) {
                        return true;
                    }
                }
                NodeKind::Index { .. } | NodeKind::SliceExpr { .. } if rd.is_none() => return true,
                _ => {}
            }
            crate::clone::walk::run_children(self.ast, k, |ch| stk.push(ch));
        }
        false
    }

    pub fn emit_format(&mut self, c: NodeId, an: &[NodeId], ln: Line) {
        let lv = self.recv_loc(an[0]);
        if self.array_kind(lv.t.unwrap()) == ArrayKind::Limited {
            let b = self.temp_builder();
            for &a in &an[1..] {
                self.emit_format_into(b.clone(), a, ln, c);
            }
            let n = self.t();
            self.l(format!("int64_t {n} = {}.len;", b.hdr));
            self.append_bytes(&lv, &format!("(const uint8_t *)({}.base)", b.hdr), &n, ln);
            return;
        }
        let v = self.array_view(&lv);
        self.note_len(&lv.stk, &v.lenlv, &lv.lenroot);
        let cnt = self.t();
        self.l(format!("int64_t {cnt} = 0;"));
        let u8_t = self.grow_u8();
        for i in 1..an.len() {
            let a = an[i];
            if i > 1 && self.fmt_piece_may_exit(a, c) && !self.fmt_later_reads_recv(an[0], an, i) {
                self.l(format!("if ({cnt}) {{ {} += {cnt}; {cnt} = 0; }}", v.lenlv));
                self.mark_flush("*");
            }
            let ctx = self.fmt_context(c, a);
            let ty = self.ast.nodes[a].expr_type.unwrap();
            if !self.simple_text(ctx, ty) {
                let (sh, tp) = (self.t(), self.top(&lv.stk));
                self.l(format!("gs_rhdr {sh} = {{ {tp}, 0 }};"));
                let bsub = Loc {
                    t: Some(u8_t),
                    stk: lv.stk.clone(),
                    hdr: sh.clone(),
                    s: format!("{sh}.base"),
                    lenlv: format!("{sh}.len"),
                    ..Default::default()
                };
                self.emit_format_into(bsub, a, ln, c);
                self.l(format!("{cnt} += {sh}.len;"));
            } else {
                let b = Loc {
                    t: Some(u8_t),
                    stk: lv.stk.clone(),
                    lenlv: cnt.clone(),
                    ..Default::default()
                };
                self.emit_format_into(b, a, ln, c);
            }
        }
        self.l(format!("{} += {cnt};", v.lenlv));
    }
}
