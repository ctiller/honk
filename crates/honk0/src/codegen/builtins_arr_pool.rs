use crate::ast::*;
use crate::builtins::BuiltinKind;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage, TType};

use super::state::*;

fn is_c_name(x: &str) -> bool {
    let mut chars = x.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

impl<'a> CodeGen<'a> {
    pub fn literal_bytes(&self, n: NodeId, t: TypeId, out: &mut Vec<u8>) -> bool {
        if !self.is_fix(t) {
            return false;
        }
        fn put(out: &mut Vec<u8>, v: u64, sz: i64) {
            for i in 0..sz {
                out.push((v >> (8 * i)) as u8);
            }
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::NullLit) {
            return match self.ast.types[t].kind {
                TypeKind::Ref { optional: true, .. } => {
                    put(out, 0, self.fixed_size(t));
                    true
                }
                _ => false,
            };
        }
        if self.ast.nodes[n].expr_type.is_some_and(|et| et != t) {
            return false;
        }
        match self.ast.types[t].kind {
            TypeKind::PrimInt(intstorage) if intstorage != IntStorage::Varint => {
                let NodeKind::IntLit { val, .. } = self.ast.nodes[n].kind else {
                    return false;
                };
                put(out, val as u64, Self::int_size(intstorage));
                true
            }
            TypeKind::PrimBool => match self.ast.nodes[n].kind {
                NodeKind::BoolLit(b) => {
                    put(out, if b { 1 } else { 0 }, 1);
                    true
                }
                _ => false,
            },
            TypeKind::PrimFloat { is_f32 } => match self.ast.nodes[n].kind {
                NodeKind::FltLit { val, ref attr } => {
                    if is_f32 {
                        put(out, (flt_at_f32(val, attr) as f32).to_bits() as u64, 4);
                    } else {
                        put(out, val.to_bits(), 8);
                    }
                    true
                }
                _ => false,
            },
            TypeKind::Struct { inst: Some(si), .. } => {
                let NodeKind::StructLit { inits, .. } = &self.ast.nodes[n].kind else {
                    return false;
                };
                if self.ast.nodes[n].sinst != Some(si) {
                    return false;
                }
                let (sinst, sdef) = (
                    &self.ast.structinsts[si],
                    &self.ast.structs[self.ast.structinsts[si].st],
                );
                for (fi, _) in sdef.fields.iter().enumerate().filter(|(_, f)| !f.is_pad) {
                    let init = self.ast.nodes[n]
                        .field_indices
                        .iter()
                        .position(|&k| k == fi)
                        .map(|k| inits[k].val);
                    let ft = sinst.ftypes[fi].expect("field type missing");
                    match init {
                        Some(in_node) => {
                            if !self.literal_bytes(in_node, ft, out) {
                                return false;
                            }
                        }
                        None => match self.ast.types[ft].kind {
                            TypeKind::Ref { optional: true, .. } => {
                                put(out, 0, self.fixed_size(ft))
                            }
                            _ => return false,
                        },
                    }
                }
                true
            }
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                sub,
                ..
            } => {
                let NodeKind::ArrayLit {
                    elems, fill_val, ..
                } = &self.ast.nodes[n].kind
                else {
                    return false;
                };
                let k = self.arr_size(t);
                if let Some(fv) = fill_val {
                    for _ in 0..k {
                        if !self.literal_bytes(*fv, sub, out) {
                            return false;
                        }
                    }
                    return true;
                }
                if elems.len() as i64 != k {
                    return false;
                }
                elems.iter().all(|&e| self.literal_bytes(e, sub, out))
            }
            _ => false,
        }
    }

    pub fn uniform_fill_byte(&self, n: NodeId, t: TypeId) -> Option<i32> {
        let mut img = Vec::new();
        if !self.literal_bytes(n, t, &mut img) || img.is_empty() {
            return None;
        }
        let b0 = img[0];
        if img.iter().all(|&b| b == b0) {
            Some(b0 as i32)
        } else {
            None
        }
    }

    pub fn elem_value(&mut self, n: NodeId, elem: TypeId) -> String {
        if self.is_rel_ref(elem) {
            let (ev, x) = (self.t(), self.gen_x(n));
            self.l(format!("uint8_t *{ev} = (uint8_t *)({x});"));
            return ev;
        }
        if self.is_bytes_t(elem) || self.has_rel_ref(elem) {
            return String::new();
        }
        let x = self.gen_xd(n, elem);
        if matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. }) && is_c_name(&x) {
            x
        } else {
            self.snapshot(elem, &x)
        }
    }

    pub fn store_elem_at(&mut self, n: NodeId, elem: TypeId, e: &str, ev: &str, ln: Line) {
        if self.is_rel_ref(elem) {
            let facts = self.rel_value(n);
            self.emit_rel_store_at(&format!("(uint8_t *){e}"), elem, ev, ln, true, facts);
        } else if ev.is_empty() {
            self.gen_any(n, Dst::lvalue(format!("(*{e})"), Some(elem)));
        } else {
            self.store_whole(e, elem, ev);
        }
    }

    pub fn emit_push(&mut self, an: &[NodeId], nobc: bool, ln: Line) -> Vec<String> {
        let lv = self.recv_loc(an[0]);
        let v = self.array_view(&lv);
        let elem = v.elem.expect("v.elem missing");
        let ak = self.array_kind(lv.t.unwrap());
        let ev = self.elem_value(an[1], elem);
        let r#ref = if ak == ArrayKind::Limited {
            let (nl, largs, cap) = (self.t(), self.loc_args(ln), self.limited_cap(&lv));
            self.l(format!("int64_t {nl} = {};", v.len));
            if !nobc {
                self.l(format!(
                    "if ({nl} >= {cap}) gs_checkfail(3, {nl} + 1, {cap}, 0, GS_E_CAPACITY, {largs});"
                ));
            }
            let (e, ct, eaddr) = (self.t(), self.ct(elem, true), self.elem_addr(&v, &nl));
            self.l(format!("{ct} *{e} = ({ct} *)({eaddr});"));
            self.store_elem_at(an[1], elem, &e, &ev, ln);
            let lencast = self.len_cast(&lv);
            self.l(format!("{} = ({lencast})({nl} + 1);", v.lenlv));
            e
        } else {
            assert!(!lv.stk.is_empty());
            self.note_len(&lv.stk, &v.lenlv, &lv.lenroot);
            if !ev.is_empty() && !self.is_rel_ref(elem) {
                self.emit_val_store(&lv.stk, elem, &ev);
                self.l(format!("{}++;", v.lenlv));
                let (ct, top, fsz) = (
                    self.ct(elem, true),
                    self.top(&lv.stk),
                    self.fixed_size(elem),
                );
                let r = format!("(({ct} *)({top} - {fsz}))");
                return vec![self.new_elem_result(&r, elem, &lv, ln)];
            }
            let (e, top) = (self.t(), self.top(&lv.stk));
            if self.is_bytes_t(elem) {
                self.l(format!("uint8_t *{e} = {top};"));
            } else {
                let ct = self.ct(elem, true);
                self.l(format!("{ct} *{e} = ({ct} *){top};"));
            }
            if self.is_rel_ref(elem) {
                let facts = self.rel_value(an[1]);
                self.emit_rel_store(&lv.stk, elem, &ev, ln, facts);
            } else {
                self.gen_construct(an[1], &lv.stk, Some(elem), "");
            }
            self.l(format!("{}++;", v.lenlv));
            e
        };
        vec![self.new_elem_result(&r#ref, elem, &lv, ln)]
    }

    pub fn new_elem_result(&mut self, e: &str, elem: TypeId, lv: &Loc, ln: Line) -> String {
        if !matches!(self.ast.types[elem].kind, TypeKind::Ref { .. }) {
            return e.to_string();
        }
        if let TypeKind::Ref {
            len_storage: Some(_),
            ..
        } = self.ast.types[elem].kind
        {
            let bloc = self.bytes_loc(e, elem, lv);
            return self.load_loc(bloc, elem, ln);
        }
        self.snapshot(elem, &format!("*{e}"))
    }

    pub fn emit_append(&mut self, an: &[NodeId], nobc: bool, ln: Line) {
        let lv = self.recv_loc(an[0]);
        let v = self.array_view(&lv);
        let elem = v.elem.expect("v.elem missing");
        let ak = self.array_kind(lv.t.unwrap());
        let mut src = an[1];
        if let NodeKind::Call { .. } = self.ast.nodes[src].kind
            && self.ast.nodes[src]
                .call_info
                .as_ref()
                .is_some_and(|ci| ci.builtin == BuiltinKind::Copy as i32)
        {
            src = self.ast.arg_nodes(src)[0];
        }
        let st = self.ast.nodes[src].expr_type.unwrap();
        let asrun = self.is_resz(st)
            || matches!(
                self.ast.types[st].kind,
                TypeKind::Array {
                    akind: ArrayKind::Var,
                    ..
                }
            );
        let fresh = matches!(self.ast.nodes[src].kind, NodeKind::Call { .. }) || self.is_ctl(src);
        if ak != ArrayKind::Limited {
            self.note_len(&lv.stk, &v.lenlv, &lv.lenroot);
        }
        if fresh && asrun && ak != ArrayKind::Limited {
            let nn = self.t();
            self.l(format!("int64_t {nn} = 0;"));
            self.gen_any(src, Dst::stack(&lv.stk, Some(st), &nn));
            self.l(format!("{} += {nn};", v.lenlv));
            return;
        }
        if fresh
            && matches!(
                self.ast.types[st].kind,
                TypeKind::Array {
                    akind: ArrayKind::Limited,
                    ..
                }
            )
            && self.arr_size(st) < 0
            && ak != ArrayKind::Limited
        {
            let (base, nn, bytes, top, fsz) = (
                self.t(),
                self.t(),
                self.t(),
                self.top(&lv.stk),
                self.fixed_size(elem),
            );
            self.l(format!("uint8_t *{base} = {top};"));
            self.gen_any(src, Dst::stack(&lv.stk, Some(st), ""));
            self.l(format!("int64_t {nn} = *(gs_u32 *)({base} + 4);\nint64_t {bytes} = {nn} * {fsz};\nmemmove({base}, {base} + 8, (size_t){bytes});"));
            let top_w = self.top_w(&lv.stk);
            self.l(format!("{top_w} = {base} + {bytes};\n{} += {nn};", v.lenlv));
            return;
        }
        if let NodeKind::ArrayLit { .. } = self.ast.nodes[src].kind
            && (self.is_bytes_t(elem) || self.has_rel_ref(elem))
        {
            if self.is_bytes_t(elem) {
                let nn = self.t();
                self.l(format!("int64_t {nn} = 0;"));
                self.gen_array_lit(src, &lv.stk, &nn, None);
                self.l(format!("{} += {nn};", v.lenlv));
                return;
            }
            let count = self.lit_count(src);
            let (ol, at) = if ak == ArrayKind::Limited {
                let (o, largs, cap) = (self.t(), self.loc_args(ln), self.limited_cap(&lv));
                self.l(format!("int64_t {o} = {};", v.len));
                if !nobc {
                    self.l(format!(
                        "if ({o} + {count} > {cap}) gs_checkfail(3, {o} + {count}, {cap}, 0, GS_E_CAPACITY, {largs});"
                    ));
                }
                let addr = self.elem_addr(&v, &o);
                (o, addr)
            } else {
                (String::new(), self.top(&lv.stk))
            };
            let (rt, p) = (self.ct(st, true), self.t());
            self.l(format!("{rt} *{p} = ({rt} *)({at});"));
            self.fixed_array_lit_at(src, &format!("(*{p})"), true);
            if ak == ArrayKind::Limited {
                let lencast = self.len_cast(&lv);
                self.l(format!("{} = ({lencast})({ol} + {count});", v.lenlv));
            } else {
                let fsz = self.fixed_size(elem);
                self.bump(&lv.stk, &(count * fsz).to_string());
                self.l(format!("{} += {count};", v.lenlv));
            }
            return;
        }
        let se = self.gen_src_elems(src);
        let nn = self.t();
        self.l(format!("int64_t {nn} = {};", se.n));
        if ak == ArrayKind::Limited {
            let ol = self.t();
            let eaddr = self.elem_addr(&v, &ol);
            let (largs, cap, copy_fn, fsz) = (
                self.loc_args(ln),
                self.limited_cap(&lv),
                Self::copy_fn(),
                self.fixed_size(elem),
            );
            self.l(format!("int64_t {ol} = {};", v.len));
            if !nobc {
                self.l(format!(
                    "if ({ol} + {nn} > {cap}) gs_checkfail(3, {ol} + {nn}, {cap}, 0, GS_E_CAPACITY, {largs});"
                ));
            }
            self.l(format!(
                "{copy_fn}({eaddr}, {}, (size_t)({nn} * {fsz}));",
                se.elems
            ));
            let lencast = self.len_cast(&lv);
            self.l(format!("{} = ({lencast})({ol} + {nn});", v.lenlv));
            return;
        }
        assert!(!lv.stk.is_empty());
        self.emit_copy_elems(&lv.stk, elem, &se.elems, &nn);
        self.l(format!("{} += {nn};", v.lenlv));
    }

    pub fn slice_len(
        &mut self,
        n: NodeId,
        elem: TypeId,
        ln: Line,
        error: &str,
        msg: Option<NodeId>,
    ) -> String {
        let (nv, x) = (self.t(), self.gen_x(n));
        self.l(format!("int64_t {nv} = (int64_t)({x});"));
        let esz = self.fixed_size(elem);
        let check = format!("3, {nv}, (int64_t)(GS_STACK_RESERVE / {esz}), 0");
        let fail = self.fail_call(&check, error, msg, ln);
        self.l(format!(
            "if ((uint64_t){nv} > GS_STACK_RESERVE / {esz}) {fail};"
        ));
        nv
    }

    /// A failed check's call (effects §3.3): `check` is its Check member's
    /// kind and operands, and the caller's message `msg`, if any, replaces
    /// `error`'s in the default abort (language §9.3).
    pub fn fail_call(&mut self, check: &str, error: &str, msg: Option<NodeId>, ln: Line) -> String {
        let largs = self.loc_args(ln);
        if let Some(m) = msg
            && let NodeKind::StrLit { val, .. } = &self.ast.nodes[m].kind
        {
            let (cstr, sz) = (Self::c_str(val), val.len());
            return format!("gs_checkfail_msg({check}, (const uint8_t *){cstr}, {sz}, {largs})");
        }
        // An interpolated message is built only on the failing path.
        if let Some(m) = msg
            && self.ast.surface.fliterals.contains(&m)
        {
            let mark = self.body.len();
            let ind = std::mem::replace(&mut self.ind, 1);
            // Its storage is never released: the failing path does not return.
            let saves: Vec<usize> = self.cscopes.iter().map(|s| s.saves.len()).collect();
            let text = self.gen_x(m);
            for (s, &n) in self.cscopes.iter_mut().zip(&saves) {
                s.saves.truncate(n);
            }
            self.ind = ind;
            let built = self.body.split_off(mark);
            return format!(
                "{{\n{built}    gs_checkfail_msg({check}, (const uint8_t *)({text}).data, (int64_t)({text}).len, {largs});\n}}"
            );
        }
        format!("gs_checkfail({check}, {error}, {largs})")
    }

    pub fn bulk_default_loop(&mut self, loop_node: NodeId) -> bool {
        let n = &self.ast.nodes[loop_node];
        let NodeKind::ForLoop { body, iter, .. } = &n.kind else {
            return false;
        };
        let (None, Some(vdef_id)) = (n.idx_def, n.vdef) else {
            return false;
        };
        let vd = &self.ast.vardefs[vdef_id];
        if vd.captured
            || !matches!(
                vd.ty.map(|t| &self.ast.types[t].kind),
                Some(TypeKind::PrimInt(IntStorage::I64))
            )
        {
            return false;
        }
        let NodeKind::Block {
            stmts, tail: None, ..
        } = &self.ast.nodes[*body].kind
        else {
            return false;
        };
        if stmts.len() != 1 {
            return false;
        }
        let unref = |mut id: NodeId| -> NodeId {
            if let NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } = self.ast.nodes[id].kind
            {
                id = expr;
            }
            id
        };
        let lenof = |cg: &CodeGen, dot_node: NodeId, arr: NodeId| -> bool {
            match &cg.ast.nodes[dot_node].kind {
                NodeKind::Dot { obj, name, .. } => {
                    cg.ast.nodes[dot_node].field_idx < 0
                        && name == "len"
                        && cg.same_path(*obj, unref(arr))
                }
                _ => false,
            }
        };
        let (mut arr, mut val, mut end, mut append) = (None, None, None, false);
        let s0 = &self.ast.nodes[stmts[0]];
        match s0.kind {
            NodeKind::Assign { op, lhs, rhs }
                if (op == TType::Assign || op == TType::DotAssign) && n.iter_kind == 1 =>
            {
                if let NodeKind::Index { obj, idx } = self.ast.nodes[lhs].kind
                    && self.ast.nodes[idx].vdef == Some(vdef_id)
                    && lenof(self, *iter, obj)
                {
                    arr = Some(obj);
                    val = Some(rhs);
                }
            }
            NodeKind::Call { .. }
                if s0
                    .call_info
                    .as_ref()
                    .is_some_and(|ci| ci.builtin == BuiltinKind::Push as i32)
                    && n.iter_kind == 0 =>
            {
                let args = self.ast.arg_nodes(stmts[0]);
                if args.len() == 2
                    && let NodeKind::RangeExpr { lo, hi } = self.ast.nodes[*iter].kind
                {
                    let is_id_or_lit = matches!(
                        self.ast.nodes[hi].kind,
                        NodeKind::Ident { .. } | NodeKind::IntLit { .. }
                    );
                    let is_i64 = matches!(
                        self.ast.nodes[*iter]
                            .expr_type
                            .map(|t| &self.ast.types[t].kind),
                        Some(TypeKind::PrimInt(IntStorage::I64))
                    );
                    if lenof(self, lo, args[0]) && is_id_or_lit && is_i64 {
                        arr = Some(args[0]);
                        val = Some(args[1]);
                        end = Some(hi);
                        append = true;
                    }
                }
            }
            _ => return false,
        }
        let (Some(arr), Some(val)) = (arr, val) else {
            return false;
        };
        let mut ty = self.ast.nodes[unref(arr)].expr_type.unwrap();
        if let TypeKind::Ref { sub, .. } = self.ast.types[ty].kind {
            ty = sub;
        }
        let elem = match self.ast.types[ty].kind {
            TypeKind::Array { sub, .. } if append && self.is_resz(ty) => sub,
            TypeKind::Slice { sub, .. } if !append => sub,
            _ => return false,
        };
        if self.field_chain_root(unref(arr), true).is_none() || !self.zero_default_value(val, elem)
        {
            return false;
        }
        let lv = self.recv_loc(arr);
        let view = self.array_view(&lv);
        let esz = self.fixed_size(elem);
        if append {
            let end = end.unwrap();
            self.note_len(&lv.stk, &view.lenlv, &lv.lenroot);
            let (first, limit, ex) = (self.t(), self.t(), self.gen_x(end));
            let top = self.top(&lv.stk);
            self.l(format!(
                "int64_t {first} = {};\nint64_t {limit} = {ex};\nif ({limit} > {first}) {{",
                view.len
            ));
            self.l(format!(
                "    if ((uint64_t){limit} > GS_STACK_RESERVE / {esz}) gs_stack_overflow({top});"
            ));
            self.l(format!(
                "    GS_MEMZERO({top}, (size_t)(({limit} - {first}) * {esz}));"
            ));
            self.bump(&lv.stk, &format!("({limit} - {first}) * {esz}"));
            self.l(format!("    {} = {limit};\n}}", view.lenlv));
        } else {
            self.l(format!(
                "if ({}) GS_MEMZERO({}, (size_t)({} * {esz}));",
                view.len, view.elems, view.len
            ));
        }
        true
    }
}
