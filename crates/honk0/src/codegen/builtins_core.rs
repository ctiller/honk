use std::fmt::Write;

use crate::ast::*;
use crate::builtins::{BuiltinKind, builtin_by_kind};
use crate::token::ArrayKind;

use super::state::*;

impl<'a> CodeGen<'a> {
    pub fn queue_for(&mut self, t: TypeId) -> String {
        self.usesthreads = true;
        let m = self.mangle(t);
        if let Some(name) = self.queues.get(&m) {
            return name.clone();
        }
        let name = self.unique(format!("gs_q_{m}"));
        let _ = writeln!(self.data, "static gs_queue {name} = GS_QUEUE_INIT;");
        self.queues.insert(m, name.clone());
        name
    }

    pub fn recv_loc(&mut self, n: NodeId) -> Loc {
        let mut lv = self.gen_loc(n);
        let t = lv.t.expect("Loc t missing");
        if let TypeKind::Ref { len_storage, .. } = self.ast.types[t].kind {
            let mut orig = lv.clone();
            self.deref_loc(&mut orig);
            if lv.viaref
                && lv.val
                && len_storage.is_none()
                && (orig.stk.is_empty() || !self.cacheable_stk(&orig.stk))
            {
                lv.s = self.snapshot(t, &lv.s);
                self.deref_loc(&mut lv);
            } else {
                lv = orig;
            }
            return lv;
        }
        if !lv.viaref || (!lv.stk.is_empty() && self.cacheable_stk(&lv.stk)) {
            return lv;
        }
        self.pin_loc(&mut lv);
        lv
    }

    pub fn len_cast(&mut self, lv: &Loc) -> String {
        let t = lv.t.expect("Loc t missing");
        match self.ast.types[t].kind {
            TypeKind::Array {
                akind: ArrayKind::Limited,
                ..
            } if !lv.val => "uint32_t".to_string(),
            TypeKind::Array {
                akind: ArrayKind::Limited | ArrayKind::Var,
                ..
            } => Self::int_ct(self.len_store(t), false).to_string(),
            _ => "int64_t".to_string(),
        }
    }

    pub fn emit_builtin(&mut self, c: NodeId, d0: Dst) -> Vec<String> {
        let an = self.ast.arg_nodes(c);
        let ln = self.ast.nodes[c].line;
        let bkind_id = self.ast.nodes[c].call_info.as_ref().unwrap().builtin;
        let bdef = builtin_by_kind(bkind_id);
        match bdef.kind {
            BuiltinKind::Print => {
                // A text slice is evaluated before the buffer for it and the
                // newline is claimed, so a call in it holds no data stack
                // (language §7.8).
                let slice = match an[..] {
                    [a] => self.ast.nodes[a].expr_type.is_some_and(|t| {
                        self.simple_text(self.fmt_context(c, a), t)
                            && self.ast.types[t].slice_sub().is_some()
                    }),
                    _ => false,
                };
                let text = slice.then(|| self.gen_src_elems(an[0]));
                let mut b = self.temp_builder();
                if let Some(se) = text {
                    let n = self.t();
                    self.l(format!("int64_t {n} = {};", se.n));
                    self.append_bytes(&b, &format!("(const uint8_t *)({})", se.elems), &n, ln);
                } else {
                    for &a in &an {
                        self.emit_format_into(b.clone(), a, ln, c);
                    }
                }
                self.render_lit(&mut b, "\n");
                self.l(format!("gs_out_bytes({}.base, {}.len);", b.hdr, b.hdr));
                vec![]
            }
            BuiltinKind::Str => self.emit_str(c, &an, d0, ln),
            BuiltinKind::Format => {
                self.emit_format(c, &an, ln);
                vec![]
            }
            BuiltinKind::Assert => {
                if self.branch_chain(an[0]) {
                    let ok = self.lbl();
                    self.gen_branch(an[0], true, ok.clone(), -1);
                    let args = self.loc_args(ln);
                    self.l(format!("gs_abort(GS_E_ASSERT, {args});\n{ok}:;"));
                    return vec![];
                }
                let x = self.gen_truth(an[0]);
                let args = self.loc_args(ln);
                self.l(format!("if (!({x})) gs_abort(GS_E_ASSERT, {args});"));
                vec![]
            }
            BuiltinKind::Assume => vec![],
            BuiltinKind::ContractFail => {
                let x = self.gen_pure(an[0]);
                let args = self.loc_args(ln);
                self.l(format!("gs_contract_fail({x}.data, {x}.len, {args});"));
                vec![]
            }
            BuiltinKind::Abort => {
                let x = self.gen_pure(an[0]);
                let args = self.loc_args(ln);
                self.l(format!("gs_abort_msg({x}.data, {x}.len, {args});"));
                vec![]
            }
            BuiltinKind::NativeStackOverflowAbort => {
                self.l(
                    "gs_abort_msg((const uint8_t *)\"native call stack overflow\", 26, NULL, 0);",
                );
                vec![]
            }
            BuiltinKind::Exit => {
                let x = self.gen_x(an[0]);
                self.l(format!("gs_exit({x});"));
                vec![]
            }
            BuiltinKind::Copy => {
                let expr_type = self.ast.nodes[c].expr_type.expect("Copy expr_type missing");
                if !matches!(self.ast.types[expr_type].kind, TypeKind::Slice { .. }) {
                    let lv = self.gen_loc(an[0]);
                    return vec![self.load_loc(lv, expr_type, ln)];
                }
                let ret_type = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
                self.ast.nodes[c].expr_type = Some(ret_type);
                let lv = self.gen_loc(c);
                self.ast.nodes[c].expr_type = Some(expr_type);
                vec![self.load_loc(lv, expr_type, ln)]
            }
            BuiltinKind::MoveFrom => {
                let rlv = self.recv_loc(an[0]);
                let dst = self.array_view(&rlv);
                let (base, count) = (self.t(), self.t());
                self.l(format!(
                    "uint8_t *{base} = (uint8_t *)({});\nint64_t {count} = {};",
                    dst.elems, dst.len
                ));
                let src = self.gen_pure(an[1]);
                let loc_args = self.loc_args(ln);
                self.l(format!(
                    "if ({count} != {src}.len) gs_checkfail(2, 0, {src}.len, {count}, GS_E_MOVEFROM, {loc_args});"
                ));
                let elem = dst.elem.expect("dst elem missing");
                let size = self.fixed_size(elem);
                if size != 0 {
                    self.l(format!(
                        "if ({count} && {src}.data) memmove({base}, {src}.data, (size_t){count} * {size});"
                    ));
                }
                vec![]
            }
            BuiltinKind::ToBytes => self.emit_to_bytes(&an, d0, ln),
            BuiltinKind::BytesOf => self.emit_bytes_of(c, &an, ln),
            BuiltinKind::FromBytes => self.emit_from_bytes(c, &an, d0, ln),
            BuiltinKind::Default => {
                let t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
                let mut tv = self.t();
                self.fixed_local(t, &mut tv, "", false);
                if !self.has_field_defaults(t) {
                    self.emit_default_into(&tv, t);
                } else {
                    let def_init = self.ast.nodes[c]
                        .call_info
                        .as_ref()
                        .unwrap()
                        .default_init
                        .expect("default_init missing");
                    if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
                        let i = self.t();
                        let arr_sz = self.arr_size(t);
                        self.l(format!("for (int64_t {i} = 0; {i} < {arr_sz}; {i}++) {{"));
                        self.ind += 1;
                        self.push_sc(SC_PLAIN);
                        self.gen_any(def_init, Dst::lvalue(format!("{tv}.e[{i}]"), Some(sub)));
                        self.pop_sc();
                        self.ind -= 1;
                        self.l("}");
                    } else {
                        self.gen_any(def_init, Dst::lvalue(tv.clone(), Some(t)));
                    }
                }
                vec![tv]
            }
            BuiltinKind::HardwareThreads => vec!["gs_hardware_threads()".to_string()],
            BuiltinKind::EmbedFile => {
                let blob = self.ast.nodes[c]
                    .call_info
                    .as_ref()
                    .unwrap()
                    .embedded_blob
                    .clone()
                    .expect("embedded_blob missing");
                let t = self.t();
                let ret_t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
                let ct = self.ct(ret_t, true);
                let (raw, sz) = (self.blob_raw(&blob), blob.len());
                self.l(format!("{ct} {t} = {{ {raw}, {sz} }};"));
                vec![t]
            }
            BuiltinKind::ThreadWait => {
                self.usesthreads = true;
                let t = self.t();
                let loc_args = self.loc_args(ln);
                let id = self.gen_x(an[0]);
                if an.len() == 1 {
                    self.l(format!(
                        "uint8_t {t} = gs_thread_wait({id}, NULL, NULL, {loc_args});"
                    ));
                    return vec![t];
                }
                let (m, n) = (self.t(), self.t());
                self.l(format!("uint8_t *{m};\nint64_t {n};"));
                self.l(format!(
                    "uint8_t {t} = gs_thread_wait({id}, &{m}, &{n}, {loc_args});\nif ({m}) {{"
                ));
                self.ind += 1;
                let rlv = self.recv_loc(an[1]);
                self.append_bytes(&rlv, &m, &n, ln);
                self.l(format!("gs_free_msg({m});"));
                self.ind -= 1;
                self.l("}");
                vec![t]
            }
            BuiltinKind::ThreadSpawn | BuiltinKind::ThreadSpawnContained => {
                self.emit_thread_spawn(c, &an)
            }
            BuiltinKind::QPut => {
                let t = self.ast.nodes[an[0]].expr_type.unwrap();
                let q = self.queue_for(t);
                let ok = self.t();
                if self.is_resz(t) {
                    let mut src = self.gen_loc(an[0]);
                    if matches!(self.ast.types[src.t.unwrap()].kind, TypeKind::Ref { .. }) {
                        self.deref_loc(&mut src);
                    }
                    let mut stk = String::new();
                    let base = self.bytes_temp(&mut stk);
                    self.emit_rz_image(src, t, &stk, ln);
                    let top = self.top(&stk);
                    self.l(format!(
                        "uint8_t {ok} = gs_qput(&{q}, {base}, {top} - {base});"
                    ));
                } else if self.is_bytes_t(t) {
                    let p = self.gen_ptr(an[0], None);
                    let szx = self.size_x(t, &p);
                    self.l(format!("uint8_t {ok} = gs_qput(&{q}, {p}, {szx});"));
                } else {
                    let mut tv = self.t();
                    let x = self.gen_x(an[0]);
                    self.fixed_local(t, &mut tv, &x, false);
                    let fsz = self.fixed_size(t);
                    self.l(format!("uint8_t {ok} = gs_qput(&{q}, &{tv}, {fsz});"));
                }
                vec![ok]
            }
            BuiltinKind::QLimit => {
                let qtype = self.ast.nodes[c]
                    .call_info
                    .as_ref()
                    .unwrap()
                    .qtype
                    .expect("qtype missing");
                let q = self.queue_for(qtype);
                let n = self.gen_x(an[0]);
                let loc_args = self.loc_args(ln);
                self.l(format!("gs_qlimit(&{q}, {n}, {loc_args});"));
                vec![]
            }
            BuiltinKind::QGet | BuiltinKind::QPoll => {
                let t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
                let q = self.queue_for(t);
                let nn = self.t();
                let poll = self.ast.nodes[c]
                    .call_info
                    .as_ref()
                    .unwrap()
                    .ret_types
                    .len()
                    > 1;
                if bdef.kind == BuiltinKind::QPoll {
                    self.l(format!("gs_qnode *{nn} = gs_qpoll(&{q});"));
                } else if poll {
                    let x = self.gen_x(an[0]);
                    self.l(format!("gs_qnode *{nn} = gs_qwait(&{q}, {x});"));
                } else {
                    self.l(format!("gs_qnode *{nn} = gs_qget(&{q});"));
                }
                let got = if poll {
                    let g = self.t();
                    self.l(format!("uint8_t {g} = {nn} != NULL;"));
                    g
                } else {
                    String::new()
                };
                if self.is_resz(t) {
                    self.emit_core_types();
                    let mut stk = if d0.k == DstKind::Stack && !d0.lenlv.is_empty() {
                        d0.s.clone()
                    } else {
                        String::new()
                    };
                    let mut lenlv = if d0.k == DstKind::Stack {
                        d0.lenlv.clone()
                    } else {
                        String::new()
                    };
                    let mut hv = String::new();
                    if stk.is_empty() {
                        hv = self.rz_temp(t, &mut stk);
                        lenlv = self.rz_len_lv(t, &hv);
                    }
                    let fo = self.is_frame_obj(t);
                    let cnt = if fo {
                        format!("{}.len", self.fo_tail_hdr(t, &lenlv))
                    } else {
                        lenlv.clone()
                    };
                    let mut image = format!("(uint8_t *)({nn} + 1) + 8");
                    let mut n = format!("({nn}->size - 8)");
                    if fo {
                        let top = self.top(&stk);
                        let th = self.fo_tail_hdr(t, &lenlv);
                        self.l(format!(
                            "GS_MEMZERO(&{lenlv}, sizeof({lenlv}));\n{th}.base = {top};"
                        ));
                    } else if poll {
                        self.l(format!("{lenlv} = 0;"));
                    }
                    self.l(if poll {
                        format!("if ({nn}) {{")
                    } else {
                        "{".to_string()
                    });
                    self.ind += 1;
                    if fo {
                        let pre = self.fo_prefix_size(t);
                        self.l(format!("GS_MEMCPY(&{lenlv}, {image}, {pre});"));
                        image = format!("{image} + {pre}");
                        n = format!("({nn}->size - 8 - {pre})");
                    }
                    let top = self.top(&stk);
                    self.l(format!("{cnt} = *(gs_i64 *)({nn} + 1);"));
                    self.l(format!("GS_MEMCPY({top}, {image}, (size_t){n});"));
                    self.bump(&stk, &n);
                    self.l(format!("free({nn});"));
                    self.ind -= 1;
                    self.l("}");
                    return if poll { vec![hv, got] } else { vec![hv] };
                }
                if self.is_bytes_t(t) {
                    let (stk, base) = if d0.k == DstKind::Stack {
                        let b = self.t();
                        let top = self.top(&d0.s);
                        self.l(format!("uint8_t *{b} = {top};"));
                        (d0.s.clone(), b)
                    } else {
                        let s = self.alloc_stk(false);
                        let b = self.t();
                        let top = self.top(&s);
                        self.l(format!("uint8_t *{b} = {top};"));
                        self.save_base(false, &s, &b);
                        (s, b)
                    };
                    self.l(if poll {
                        format!("if ({nn}) {{")
                    } else {
                        "{".to_string()
                    });
                    self.ind += 1;
                    let top = self.top(&stk);
                    self.l(format!("GS_MEMCPY({top}, {nn} + 1, (size_t){nn}->size);"));
                    self.bump(&stk, &format!("{nn}->size"));
                    self.l(format!("free({nn});"));
                    self.ind -= 1;
                    if poll {
                        self.l("} else {");
                        self.ind += 1;
                        let mb = self.min_bytes(t, true);
                        let top = self.top(&stk);
                        self.l(format!("GS_MEMZERO({top}, {mb});"));
                        self.bump(&stk, &mb.to_string());
                        self.ind -= 1;
                    }
                    self.l("}");
                    return if poll { vec![base, got] } else { vec![base] };
                }
                let mut tv = self.t();
                self.fixed_local(t, &mut tv, "", false);
                let fsz = self.fixed_size(t);
                if fsz == 0 {
                    self.l(format!("GS_MEMZERO(&{tv}, sizeof({tv}));\nfree({nn});"));
                } else if poll {
                    self.l(format!("GS_MEMZERO(&{tv}, sizeof({tv}));"));
                    self.l(format!(
                        "if ({nn}) {{ GS_MEMCPY(&{tv}, {nn} + 1, sizeof({tv})); free({nn}); }}"
                    ));
                } else {
                    self.l(format!(
                        "GS_MEMCPY(&{tv}, {nn} + 1, sizeof({tv}));\nfree({nn});"
                    ));
                }
                if poll { vec![tv, got] } else { vec![tv] }
            }
            BuiltinKind::Push => self.emit_push(&an, self.ast.nodes[c].nobc, ln),
            BuiltinKind::Append => {
                self.emit_append(&an, self.ast.nodes[c].nobc, ln);
                vec![]
            }
            BuiltinKind::IndexOf => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let rx = self.gen_x(an[1]);
                let elem = v.elem.expect("v.elem missing");
                let esz = self.fixed_size(elem);
                vec![format!(
                    "(((uint8_t *)({rx}) - (uint8_t *)({})) / {esz})",
                    v.elems
                )]
            }
            BuiltinKind::CheckLength => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let elem = v.elem.expect("v.elem missing");
                vec![self.slice_len(an[1], elem, ln, "GS_E_ARRAYLEN", an.get(2).copied())]
            }
            BuiltinKind::RangeIndex => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let sv = self.gen_pure(an[1]);
                let elem = v.elem.expect("v.elem missing");
                let esz = self.fixed_size(elem);
                let i = self.t();
                self.l(format!("int64_t {i} = 0;"));
                let pool_check = self.ast.nodes[c].call_info.as_ref().unwrap().pool_check;
                if !pool_check {
                    self.l(format!(
                        "if ({sv}.len) {i} = ((uint8_t *){sv}.data - (uint8_t *)({})) / {esz};",
                        v.elems
                    ));
                } else {
                    self.l(format!("if ({sv}.len) {{"));
                    self.ind += 1;
                    let off = self.t();
                    self.l(format!(
                        "uint64_t {off} = (uint64_t)((uintptr_t){sv}.data - (uintptr_t)({}));",
                        v.elems
                    ));
                    let lo = format!("(int64_t)({off} / {esz})");
                    let check = format!("2, {lo}, {lo} + {sv}.len, {}", v.len);
                    let fail = self.fail_call(&check, "GS_E_ARRAYSLICE", an.get(2).copied(), ln);
                    self.l(format!(
                        "if ({off} % {esz} || {off} / {esz} >= (uint64_t)({}) || (uint64_t){sv}.len > (uint64_t)({}) - {off} / {esz}) {fail};\n{i} = (int64_t)({off} / {esz});",
                        v.len, v.len
                    ));
                    self.ind -= 1;
                    self.l("}");
                }
                vec![i]
            }
            BuiltinKind::Pop => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let elem = v.elem.expect("v.elem missing");
                let esz = self.fixed_size(elem);
                let ak = self.array_kind(rlv.t.unwrap());
                let nobc = self.ast.nodes[c].nobc;

                let at: String = if ak == ArrayKind::GrowShrink || ak == ArrayKind::Grow {
                    self.note_len(&rlv.stk, &v.lenlv, &rlv.lenroot);
                    if !nobc {
                        let loc_args = self.loc_args(ln);
                        self.l(format!(
                            "if ({} <= 0) gs_checkfail(2, -1, 0, 0, GS_E_POP, {loc_args});",
                            v.len
                        ));
                    }
                    let top_w = self.top_w(&rlv.stk);
                    self.l(format!("{}--;\n{top_w} -= {esz};", v.lenlv));
                    self.top(&rlv.stk)
                } else {
                    let nl = self.t();
                    self.l(format!("int64_t {nl} = {} - 1;", v.len));
                    if !nobc {
                        let loc_args = self.loc_args(ln);
                        self.l(format!(
                            "if ({nl} < 0) gs_checkfail(2, -1, 0, 0, GS_E_POP, {loc_args});"
                        ));
                    }
                    let lencast = self.len_cast(&rlv);
                    let eaddr = self.elem_addr(&v, &nl);
                    self.l(format!("{} = ({lencast}){nl};", v.lenlv));
                    format!("({eaddr})")
                };
                if self.is_rel_ref(elem) {
                    let bloc = self.bytes_loc(&at, elem, &rlv);
                    let ret_t = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
                    vec![self.load_loc(bloc, ret_t, ln)]
                } else {
                    let ct = self.ct(elem, true);
                    vec![format!("(*({ct} *){at})")]
                }
            }
            BuiltinKind::PopN => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let ak = self.array_kind(rlv.t.unwrap());
                if ak != ArrayKind::Limited {
                    self.note_len(&rlv.stk, &v.lenlv, &rlv.lenroot);
                }
                let nn = self.gen_pure(an[1]);
                let ol = self.t();
                let loc_args = self.loc_args(ln);
                self.l(format!("int64_t {ol} = {};", v.len));
                if nn != "0" && !self.ast.nodes[c].nobc {
                    self.l(format!(
                        "if ((uint64_t)({nn}) > (uint64_t){ol}) gs_checkfail(2, {ol} - (int64_t)({nn}), {ol}, {ol}, GS_E_POPN, {loc_args});"
                    ));
                }
                let lencast = self.len_cast(&rlv);
                self.l(format!(
                    "{} = ({lencast})({ol} - (int64_t)({nn}));",
                    v.lenlv
                ));
                if ak == ArrayKind::GrowShrink || ak == ArrayKind::Grow {
                    let elem = v.elem.expect("v.elem missing");
                    let fsz = self.fixed_size(elem);
                    let top_w = self.top_w(&rlv.stk);
                    self.l(format!("{top_w} -= (int64_t)({nn}) * {fsz};"));
                }
                vec![]
            }
            BuiltinKind::Resize => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let elem = v.elem.expect("v.elem missing");
                let esz = self.fixed_size(elem);
                let ak = self.array_kind(rlv.t.unwrap());
                let relref = self.is_rel_ref(elem);
                if ak != ArrayKind::Limited {
                    self.note_len(&rlv.stk, &v.lenlv, &rlv.lenroot);
                }
                let nn = self.gen_pure(an[1]);
                let ol = self.t();
                let loc_args = self.loc_args(ln);
                self.l(format!("int64_t {ol} = {};", v.len));
                self.l(format!(
                    "if ((int64_t)({nn}) < 0) gs_checkfail(2, {nn}, {ol}, {ol}, GS_E_RESIZENEG, {loc_args});"
                ));
                self.l(format!("if ({nn} < {ol}) {{"));
                self.ind += 1;
                if an.len() > 2 {
                    // resize(n, v) only grows (§3.3).
                    self.l(format!(
                        "gs_checkfail(2, {ol}, {nn}, {ol}, GS_E_RESIZEDOWN, {loc_args});"
                    ));
                }
                let lencast = self.len_cast(&rlv);
                self.l(format!("{} = ({lencast}){nn};", v.lenlv));
                if ak == ArrayKind::GrowShrink || ak == ArrayKind::Grow {
                    let top_w = self.top_w(&rlv.stk);
                    self.l(format!(
                        "{top_w} = (uint8_t *)({}) + {nn} * {esz};",
                        v.elems
                    ));
                }
                self.ind -= 1;
                if an.len() <= 2 {
                    self.l(format!("}} else if ({nn} > {ol}) {{"));
                    self.ind += 1;
                    self.l(format!(
                        "gs_checkfail(2, {nn}, {ol}, {ol}, GS_E_RESIZEFILL, {loc_args});"
                    ));
                    self.ind -= 1;
                    self.l("}");
                } else {
                    self.l("} else {");
                    self.ind += 1;
                    let fillbyte = if ak != ArrayKind::Limited && !relref {
                        self.uniform_fill_byte(an[2], elem)
                    } else {
                        None
                    };
                    let mut fv = String::new();
                    if fillbyte.is_none() {
                        if relref {
                            fv = self.t();
                            let x = self.gen_x(an[2]);
                            self.l(format!("uint8_t *{fv} = (uint8_t *)({x});"));
                        } else {
                            fv = self.gen_pure(an[2]);
                        }
                    }
                    self.l(format!("if ({nn} > {ol}) {{"));
                    self.ind += 1;
                    if ak == ArrayKind::Limited {
                        let cap = self.limited_cap(&rlv);
                        self.l(format!(
                            "if ({nn} > {cap}) gs_checkfail(3, {nn}, {cap}, 0, GS_E_CAPACITY, {loc_args});"
                        ));
                    }
                    let mut cur = String::new();
                    if ak != ArrayKind::Limited {
                        cur = self.t();
                        let top = self.top(&rlv.stk);
                        self.l(format!("uint8_t *{cur} = {top};"));
                    }
                    if let Some(fillbyte) = fillbyte {
                        let bytes = format!("({nn} - {ol}) * {esz}");
                        self.l(format!(
                            "memset({cur}, {fillbyte}, (size_t)({bytes}));\n{cur} += {bytes};"
                        ));
                    } else {
                        let iv = self.t();
                        self.l(format!("for (int64_t {iv} = {ol}; {iv} < {nn}; {iv}++) {{"));
                        self.ind += 1;
                        if relref {
                            if ak == ArrayKind::Limited {
                                let eaddr = self.elem_addr(&v, &iv);
                                self.emit_rel_store_at(
                                    &format!("(uint8_t *)({eaddr})"),
                                    elem,
                                    &fv,
                                    ln,
                                    true,
                                    RelFacts::default(),
                                );
                            } else {
                                self.emit_rel_store_at(
                                    &cur,
                                    elem,
                                    &fv,
                                    ln,
                                    true,
                                    RelFacts::default(),
                                );
                                self.l(format!("{cur} += {esz};"));
                            }
                        } else if ak == ArrayKind::Limited {
                            if v.typedelems {
                                self.l(format!("{}[{iv}] = {fv};", v.elems));
                            } else {
                                let ct = self.ct(elem, true);
                                let eaddr = self.elem_addr(&v, &iv);
                                self.l(format!("*({ct} *)({eaddr}) = {fv};"));
                            }
                        } else {
                            let ct = self.ct(elem, true);
                            self.l(format!("*({ct} *){cur} = {fv};\n{cur} += {esz};"));
                        }
                        self.ind -= 1;
                        self.l("}");
                    }
                    if !cur.is_empty() {
                        let top_w = self.top_w(&rlv.stk);
                        self.l(format!("{top_w} = {cur};"));
                    }
                    let lencast = self.len_cast(&rlv);
                    self.l(format!("{} = ({lencast}){nn};", v.lenlv));
                    self.ind -= 1;
                    self.l("}");
                    self.ind -= 1;
                    self.l("}");
                }
                vec![]
            }
            BuiltinKind::Clear => {
                let rlv = self.recv_loc(an[0]);
                let v = self.array_view(&rlv);
                let ak = self.array_kind(rlv.t.unwrap());
                if ak == ArrayKind::GrowShrink || ak == ArrayKind::Grow {
                    self.note_len(&rlv.stk, &v.lenlv, &rlv.lenroot);
                    let top_w = self.top_w(&rlv.stk);
                    self.l(format!("{top_w} = (uint8_t *)({});", v.elems));
                }
                self.l(format!("{} = 0;", v.lenlv));
                vec![]
            }
            _ => self.fail(ln, format!("builtin not implemented: {}", bdef.name)),
        }
    }
}
