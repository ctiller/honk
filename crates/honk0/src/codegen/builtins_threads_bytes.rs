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
            let TypeKind::Array { sub: elem, .. } = self.ast.types[tail_sub].kind else {
                unreachable!()
            };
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

    pub fn thread_globals(&mut self, entry: FnSpecId) -> Vec<VarDefId> {
        if let Some(res) = self.threadglobals.get(&entry) {
            return res.clone();
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut named = std::collections::BTreeSet::new();
        let mut namedtypes = std::collections::HashSet::new();
        fn rec(
            cg: &CodeGen,
            sp_id: FnSpecId,
            seen: &mut std::collections::BTreeSet<FnSpecId>,
            named: &mut std::collections::BTreeSet<VarDefId>,
            namedtypes: &mut std::collections::HashSet<TypeId>,
        ) {
            if !seen.insert(sp_id) {
                return;
            }
            let Some(body) = cg.ast.fnspecs[sp_id].body else {
                return;
            };
            fn walk(
                cg: &CodeGen,
                n: NodeId,
                seen: &mut std::collections::BTreeSet<FnSpecId>,
                named: &mut std::collections::BTreeSet<VarDefId>,
                namedtypes: &mut std::collections::HashSet<TypeId>,
            ) {
                crate::clone::walk::node_named_arrays(cg.ast, n, namedtypes, &mut |a, _| {
                    named.insert(a);
                });
                if let NodeKind::Ident { .. } = cg.ast.nodes[n].kind
                    && let Some(v) = cg.ast.nodes[n].vdef
                    && cg.ast.vardefs[v].is_global
                {
                    named.insert(v);
                }
                if let NodeKind::Call { .. } = cg.ast.nodes[n].kind
                    && let Some(ci) = &cg.ast.nodes[n].call_info
                {
                    if let Some(sp) = ci.spec {
                        rec(cg, sp, seen, named, namedtypes);
                    }
                    for &d in &ci.dispatch {
                        rec(cg, d, seen, named, namedtypes);
                    }
                    for &(_, fs) in &ci.fmt_specs {
                        rec(cg, fs, seen, named, namedtypes);
                    }
                }
                crate::clone::walk::run_children(cg.ast, n, |ch| {
                    walk(cg, ch, seen, named, namedtypes)
                });
            }
            walk(cg, body, seen, named, namedtypes);
        }
        rec(self, entry, &mut seen, &mut named, &mut namedtypes);
        // A root global lives in its components: the worker sees all of
        // them (§11.2, §3.4).
        let mut todo: Vec<VarDefId> = named.iter().copied().collect();
        while let Some(v) = todo.pop() {
            for &c in &self.ast.vardefs[v].components {
                if named.insert(c) {
                    todo.push(c);
                }
            }
        }
        let mut out = Vec::new();
        for &g in &self.ast.globals {
            let mut defs = self.ast.nodes[g].defs.clone();
            let mut i = 0;
            while i < defs.len() {
                defs.extend(self.ast.vardefs[defs[i]].components.iter().copied());
                i += 1;
            }
            for d in defs {
                if named.contains(&d)
                    && !self.gstatic.contains_key(&d)
                    && !self.gshared.contains(&d)
                {
                    out.push(d);
                }
            }
        }
        self.threadglobals.insert(entry, out.clone());
        out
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
        let t_globals = self.thread_globals(sp);
        for d in t_globals {
            let szp = self.t();
            let top = self.top(&stk);
            self.l(format!("gs_i64 *{szp} = (gs_i64 *){top};"));
            self.bump(&stk, "8");
            let lv = self.var_loc(d);
            let d_type = self.ast.vardefs[d].ty.unwrap();
            let d_reusable = self.ast.vardefs[d].reusable != 0;
            if self.is_resz(d_type) {
                self.emit_rz_image(lv, d_type, &stk, self.ast.nodes[c].line);
                if d_reusable {
                    let p = self.gpools[&d].clone();
                    let flsz = Self::fl_entry_size(&self.ast.vardefs[d]);
                    self.emit_val_store(
                        &stk,
                        self.ast.int_types[IntStorage::I64 as usize],
                        &format!("{}.len", p.0),
                    );
                    let top = self.top(&stk);
                    self.l(format!(
                        "GS_MEMCPY({top}, {}.base, (size_t)({}.len * {flsz}));",
                        p.0, p.0
                    ));
                    self.bump(&stk, &format!("{}.len * {flsz}", p.0));
                }
            } else if self.is_bytes_t(d_type) {
                let n = self.t();
                let szx = self.size_x(d_type, &lv.s);
                let top = self.top(&stk);
                self.l(format!(
                    "int64_t {n} = {szx};\nGS_MEMCPY({top}, {}, (size_t){n});",
                    lv.s
                ));
                self.bump(&stk, &n);
            } else {
                let fsz = self.fixed_size(d_type);
                let top = self.top(&stk);
                self.l(format!("GS_MEMCPY({top}, &{}, {fsz});", lv.s));
                self.bump(&stk, &fsz.to_string());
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
                self.push_arg(&mut args, pt, self.is_pool_param(sp, i), &format!("a{i}"));
            }
        }
        if ki.needssp {
            args.push("0".to_string());
        }
        if ki.located {
            let fn_line = self.ast.functions[self.ast.fnspecs[sp].sf].line;
            args.push(self.caller_loc(fn_line));
        }
        let _ = writeln!(
            b,
            "    gs_gl = calloc(1, sizeof(gs_globals_t));\n    if (!gs_gl) gs_panic(\"out of memory copying globals\");"
        );
        let t_globals = self.thread_globals(sp);
        for d in t_globals {
            let gn = self.gnames[&d].clone();
            let _ = writeln!(
                b,
                "    {{\n        int64_t sz = *(gs_i64 *)p; p += 8; uint8_t *img = p; p += sz;"
            );
            let d_type = self.ast.vardefs[d].ty.unwrap();
            let d_reusable = self.ast.vardefs[d].reusable != 0;
            if self.is_resz(d_type) {
                let stk = self.gstks[&d].clone();
                regions += 1;
                let _ = writeln!(b, "        gs_stack_init({stk});");
                if self.is_frame_obj(d_type) {
                    let th = self.fo_tail_hdr(d_type, &gn);
                    let pre = self.fo_prefix_size(d_type);
                    let _ = writeln!(
                        b,
                        "        GS_MEMCPY(&{gn}, img + 8, {pre});\n        {th}.base = {stk}->top;\n        {th}.len = *(gs_i64 *)img;\n        GS_MEMCPY({stk}->top, img + 8 + {pre}, (size_t)(sz - 8 - {pre}));\n        {stk}->top += sz - 8 - {pre};"
                    );
                } else if d_reusable {
                    let p = self.gpools[&d].clone();
                    let TypeKind::Array { sub: elem, .. } = self.ast.types[d_type].kind else {
                        unreachable!()
                    };
                    let esz = self.fixed_size(elem);
                    let flsz = Self::fl_entry_size(&self.ast.vardefs[d]);
                    regions += 1;
                    let _ = writeln!(
                        b,
                        "        int64_t cnt = *(gs_i64 *)img, ebytes = cnt * {esz};\n        {gn}.base = {stk}->top;\n        {gn}.len = cnt;\n        GS_MEMCPY({stk}->top, img + 8, (size_t)ebytes);\n        {stk}->top += ebytes;\n        gs_stack_init({});\n        {}.base = {}->top;\n        {}.len = *(gs_i64 *)(img + 8 + ebytes);\n        GS_MEMCPY({}->top, img + 16 + ebytes, (size_t)({}.len * {flsz}));\n        {}->top += {}.len * {flsz};",
                        p.1, p.0, p.1, p.0, p.1, p.0, p.1, p.0
                    );
                } else {
                    let _ = writeln!(
                        b,
                        "        {gn}.base = {stk}->top;\n        {gn}.len = *(gs_i64 *)img;\n        GS_MEMCPY({stk}->top, img + 8, (size_t)(sz - 8));\n        {stk}->top += sz - 8;"
                    );
                }
            } else if self.is_bytes_t(d_type) {
                let stk = self.gstks[&d].clone();
                regions += 1;
                let _ = writeln!(
                    b,
                    "        gs_stack_init({stk});\n        {gn} = {stk}->top;\n        GS_MEMCPY({stk}->top, img, (size_t)sz);\n        {stk}->top += sz;"
                );
            } else {
                let _ = writeln!(b, "        GS_MEMCPY(&{gn}, img, (size_t)sz);");
            }
            let _ = writeln!(b, "    }}");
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
        let TypeKind::Array { akind, .. } = self.ast.types[lv.t.unwrap()].kind else {
            unreachable!()
        };
        let copy_fn = Self::copy_fn();
        if akind == ArrayKind::Limited {
            let (ol, largs, cap) = (self.t(), self.loc_args(ln), self.limited_cap(lv));
            let eaddr = self.elem_addr(&v, &ol);
            self.l(format!(
                "int64_t {ol} = {};\nif ({ol} + {n} > {cap}) gs_abort(GS_E_CAPACITY, {largs});",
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
        let TypeKind::Array { sub: elem, .. } = self.ast.types[t].kind else {
            unreachable!()
        };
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
}
