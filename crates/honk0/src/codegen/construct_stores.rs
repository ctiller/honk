use crate::ast::*;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage, TType};

fn is_arr(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Array { .. })
}
fn is_limited(ast: &Ast, t: TypeId) -> bool {
    ast.types[t].is_array_kind(ArrayKind::Limited)
}
fn is_var_arr(ast: &Ast, t: TypeId) -> bool {
    ast.types[t].is_array_kind(ArrayKind::Var)
}
fn has_self_rel(ast: &Ast, t: TypeId) -> bool {
    matches!(
        ast.types[t].kind,
        TypeKind::Ref {
            len_storage: Some(_),
            pool: None,
            ..
        }
    )
}
fn is_agg_lit(ast: &Ast, n: NodeId) -> bool {
    matches!(
        ast.nodes[n].kind,
        NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. }
    )
}
fn is_slice(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Slice { .. })
}
fn is_arr_or_slice(ast: &Ast, t: TypeId) -> bool {
    is_arr(ast, t) || is_slice(ast, t)
}
fn is_ref(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Ref { .. })
}
fn arr_sub(ast: &Ast, t: TypeId) -> Option<TypeId> {
    match ast.types[t].kind {
        TypeKind::Array { sub, .. } => Some(sub),
        _ => None,
    }
}
fn call_bi(ast: &Ast, n: NodeId) -> i32 {
    ast.nodes[n].call_info.as_ref().map_or(-1, |ci| ci.builtin)
}
fn is_c_name(x: &str) -> bool {
    let b = x.as_bytes();
    !b.is_empty()
        && !b[0].is_ascii_digit()
        && b.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_')
}
fn is_unary_ref(ast: &Ast, n: NodeId) -> bool {
    match ast.nodes[n].kind {
        NodeKind::Unary { op, .. } => op == TType::BitAnd,
        _ => false,
    }
}
fn is_opt_ref(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Ref { optional: true, .. })
}
fn ref_info(ast: &Ast, t: TypeId) -> (IntStorage, Option<NodeId>, TypeId) {
    if let TypeKind::Ref {
        len_storage,
        pool,
        sub,
        ..
    } = ast.types[t].kind
    {
        (len_storage.unwrap_or(IntStorage::I32), pool, sub)
    } else {
        unreachable!()
    }
}
fn is_var_enum(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Enum { varmode: true, .. })
}
fn arr_ksub(ast: &Ast, t: TypeId) -> Option<(ArrayKind, TypeId)> {
    match ast.types[t].kind {
        TypeKind::Array { akind, sub, .. } => Some((akind, sub)),
        _ => None,
    }
}
fn node_ty(ast: &Ast, v: NodeId) -> Option<TypeId> {
    if let Some(vd) = ast.nodes[v].vdef {
        return ast.vardefs[vd].ty;
    }
    match ast.nodes[v].kind {
        NodeKind::Dot { .. } | NodeKind::Index { .. } => ast.nodes[v].expr_type,
        _ => None,
    }
}
fn non_null_ref_value(ast: &Ast, v: Option<NodeId>) -> bool {
    let Some(v) = v else { return false };
    if let Some(t) = node_ty(ast, v)
        && is_ref(ast, t)
    {
        return !is_opt_ref(ast, t);
    }
    is_unary_ref(ast, v)
}
fn loc_val(s: String, t: Option<TypeId>) -> Loc {
    Loc {
        s,
        t,
        val: true,
        ..Default::default()
    }
}
fn fail_ty(cg: &mut CodeGen, ln: Line, pfx: &str, t: TypeId) -> ! {
    let m = cg.mangle(t);
    cg.fail(ln, format!("{pfx} {m}"));
}
fn arr_match_same_sub(ast: &Ast, cg: &CodeGen, w: TypeId, et: TypeId) -> bool {
    is_arr(ast, w)
        && is_arr(ast, et)
        && cg.is_bytes_t(w)
        && cg.is_bytes_t(et)
        && !cg.t_eq(w, et)
        && matches!((arr_sub(ast, w), arr_sub(ast, et)), (Some(a), Some(b)) if cg.t_eq(a, b))
}
fn fix_arr_bytes(ast: &Ast, cg: &CodeGen, w: TypeId, et: TypeId) -> bool {
    cg.is_fix(et) && is_arr(ast, w) && cg.is_bytes_t(w) && is_arr_or_slice(ast, et)
}
fn is_slice_expr(ast: &Ast, n: NodeId) -> bool {
    matches!(ast.nodes[n].kind, NodeKind::SliceExpr { .. })
}

impl<'a> CodeGen<'a> {
    pub fn emit_val_store(&mut self, stk: &str, t: TypeId, x: &str) {
        let sz = self.fixed_size(t);
        if sz == 0 {
            self.l(format!("(void)({x});"));
            return;
        }
        let top = self.top(stk);
        self.store_whole(&top, t, x);
        self.bump(stk, &sz.to_string());
    }

    pub fn store_whole(&mut self, p: &str, t: TypeId, x: &str) {
        let sz = self.fixed_size(t);
        if !self.whole_store(t) {
            let ct = self.ct(t, true);
            self.l(format!("*({ct} *){p} = {x};"));
            return;
        }
        let mut v = x.to_string();
        if !is_c_name(x) {
            v = self.t();
            self.fixed_local(t, &mut v, x, false);
        }
        let w = self.t();
        let tn = match sz {
            8 => "uint64_t",
            4 => "uint32_t",
            _ => "uint16_t",
        };
        self.l(format!(
            "{tn} {w};\nGS_MEMCPY(&{w}, &{v}, {sz});\nGS_MEMCPY({p}, &{w}, {sz});"
        ));
    }

    pub fn whole_store(&self, t: TypeId) -> bool {
        let sz = self.fixed_size(t);
        (sz == 2 || sz == 4 || sz == 8)
            && match &self.ast.types[t].kind {
                TypeKind::Struct { .. } | TypeKind::Variant { .. } | TypeKind::Array { .. } => true,
                TypeKind::Enum { varmode, .. } => !varmode,
                _ => false,
            }
    }

    pub fn emit_len_check(&mut self, ls: IntStorage, n: &str) {
        if ls != IntStorage::Varint && Self::int_size(ls) < 8 {
            let max = (1u64 << (Self::int_size(ls) * 8)) - 1;
            self.l(format!(
                "if ((uint64_t)({n}) > {max}ull) gs_panic(\"array length exceeds storage range\");"
            ));
        }
    }

    pub fn emit_len_store(&mut self, stk: &str, ls: IntStorage, n: &str) {
        if ls == IntStorage::Varint {
            let top = self.top(stk);
            self.bump(stk, &format!("gs_uleb_write({top}, (uint64_t)({n}))"));
            return;
        }
        self.emit_len_check(ls, n);
        let ct = Self::int_ct(ls, true);
        let top = self.top(stk);
        self.l(format!("*({ct} *){top} = ({ct})({n});"));
        self.bump(stk, &Self::int_size(ls).to_string());
    }

    pub fn emit_array_count(&mut self, stk: &str, at: TypeId, lenlv: &str, n: &str, check: bool) {
        if is_limited(self.ast, at) {
            if check {
                self.emit_len_check(IntStorage::U32, n);
            }
            let top = self.top(stk);
            self.l(format!(
                "*(gs_u32 *){top} = (uint32_t)({n});\n*(gs_u32 *)({top} + 4) = (uint32_t)({n});"
            ));
            self.bump(stk, "8");
            return;
        }
        if !lenlv.is_empty() {
            self.l(format!("{lenlv} = {n};"));
        } else {
            let ls = self.len_store(at);
            if ls == IntStorage::Varint {
                let top = self.top(stk);
                self.bump(stk, &format!("gs_uleb_write({top}, (uint64_t)({n}))"));
            } else {
                if check {
                    self.emit_len_check(ls, n);
                }
                let ct = Self::int_ct(ls, true);
                let top = self.top(stk);
                self.l(format!("*({ct} *){top} = ({ct})({n});"));
                self.bump(stk, &Self::int_size(ls).to_string());
            }
        }
    }

    pub fn emit_varint_store(&mut self, stk: &str, x: &str) {
        let top = self.top(stk);
        self.bump(stk, &format!("gs_zig_write({top}, {x})"));
    }

    pub fn emit_rel_range_check(&mut self, rt: TypeId, off: &str, ln: Line, inroot: bool) {
        let (ls, pool, _) = ref_info(self.ast, rt);
        let bits = Self::int_size(ls) * 8;
        if bits < 64 {
            let la = self.loc_args(ln);
            if pool.is_some() {
                let max = (1u64 << bits) - 1;
                self.l(format!("#if GS_STACK_RESERVE >= (1ull << {bits})\nif ((uint64_t){off} > {max}ull) gs_abort(GS_E_RELOFF, {la});\n#endif"));
            } else {
                let (guarded, b1) = (inroot && self.relrootmax <= (1i64 << (bits - 1)), bits - 1);
                if guarded {
                    self.l(format!("#if GS_STACK_RESERVE > (1ull << {b1})"));
                }
                self.l(format!("if ({off} < -(1LL << {b1}) || {off} >= (1LL << {b1})) gs_abort(GS_E_RELOFF, {la});"));
                if guarded {
                    self.l("#endif");
                }
            }
        }
    }

    pub fn rel_value(&self, v: NodeId) -> RelFacts {
        RelFacts {
            nonnull: non_null_ref_value(self.ast, Some(v)),
            apart: false,
        }
    }

    pub fn rel_slot_apart(&self, rt: TypeId, holder: TypeId, off: i64) -> bool {
        off > 0
            && matches!(self.ast.types[holder].kind, TypeKind::Struct { .. })
            && self.is_fix(holder)
            && is_ref(self.ast, rt)
            && !is_ref(self.ast, ref_info(self.ast, rt).2)
    }

    pub fn rel_offset(&mut self, rt: TypeId, org: &str, rv: &str, ln: Line, f: RelFacts) -> String {
        let (opt, pool) = match &self.ast.types[rt].kind {
            TypeKind::Ref { optional, pool, .. } => (*optional, pool.is_some()),
            _ => (false, false),
        };
        let (addr, off) = (format!("(uint8_t *)({rv})"), self.t());
        let sub = format!("(int64_t)({addr} - ({org}))");
        let rhs = if opt && !f.nonnull {
            format!("{addr} ? {sub} : 0")
        } else {
            sub
        };
        self.l(format!("int64_t {off} = {rhs};"));
        if opt && !pool && !f.apart {
            let cond = if f.nonnull {
                format!("!{off}")
            } else {
                format!("{addr} && !{off}")
            };
            let la = self.loc_args(ln);
            self.l(format!("if ({cond}) gs_abort(GS_E_RELNULL, {la});"));
        }
        off
    }

    pub fn emit_rel_store_at(
        &mut self,
        fa: &str,
        rt: TypeId,
        rv: &str,
        ln: Line,
        inroot: bool,
        f: RelFacts,
    ) {
        let (ls, _, sub) = ref_info(self.ast, rt);
        assert!(ls != IntStorage::Varint && !self.is_resz(sub));
        let org = self.rel_origin(rt, fa);
        let off = self.rel_offset(rt, &org, rv, ln, f);
        self.emit_rel_range_check(rt, &off, ln, inroot);
        let rct = self.rel_ct(rt);
        self.l(format!("*({rct} *)({fa}) = ({rct}){off};"));
    }

    pub fn emit_rel_store(&mut self, stk: &str, rt: TypeId, rv: &str, ln: Line, f: RelFacts) {
        let (w, pool, sub) = ref_info(self.ast, rt);
        let (fa, top) = (self.t(), self.top(stk));
        self.l(format!("uint8_t *{fa} = {top};"));
        if w == IntStorage::Varint {
            assert!(!self.is_resz(sub));
            let org = self.rel_origin(rt, &fa);
            let off = self.rel_offset(rt, &org, rv, ln, f);
            let b = match pool {
                Some(_) => format!("gs_uleb_write({fa}, (uint64_t){off})"),
                None => format!("gs_zig_write({fa}, {off})"),
            };
            self.bump(stk, &b);
        } else {
            self.emit_rel_store_at(&fa, rt, rv, ln, true, f);
            self.bump(stk, &Self::int_size(w).to_string());
        }
    }

    pub fn emit_rel_self_at(
        &mut self,
        fa: &str,
        rt: TypeId,
        fieldoff: i64,
        ln: Line,
        inroot: bool,
    ) {
        let (w, pool, _) = ref_info(self.ast, rt);
        assert!(w != IntStorage::Varint);
        let bits = Self::int_size(w) * 8;
        let wn = crate::ast::types::int_storage_name(w);
        if let Some(p) = pool {
            let pn = &self.ast.vardefs[p].name;
            if !inroot {
                let msg = format!("self in {wn} in {pn} needs final address");
                self.fail(ln, &msg);
            }
            let (off, org) = (self.t(), self.rel_origin(rt, fa));
            self.l(format!(
                "int64_t {off} = (int64_t)(({fa}) - {fieldoff} - ({org}));"
            ));
            self.emit_rel_range_check(rt, &off, ln, true);
            let rct = self.rel_ct(rt);
            self.l(format!("*({rct} *)({fa}) = ({rct}){off};"));
            return;
        }
        if bits < 64 && fieldoff > (1i64 << (bits - 1)) {
            self.fail(ln, format!("self at offset {fieldoff} does not fit {wn}"));
        }
        let rct = self.rel_ct(rt);
        self.l(format!("*({rct} *)({fa}) = ({rct}){};", -fieldoff));
    }

    pub fn emit_rel_self_store(&mut self, stk: &str, rt: TypeId, fieldoff: i64, ln: Line) {
        let top = self.top(stk);
        self.emit_rel_self_at(&top, rt, fieldoff, ln, true);
        self.bump(stk, &Self::int_size(ref_info(self.ast, rt).0).to_string());
    }

    pub fn has_uninit_slots(&self, t: TypeId) -> bool {
        if let Some((ak, sub)) = arr_ksub(self.ast, t) {
            return ak == ArrayKind::Limited
                || (ak == ArrayKind::Fixed
                    && (self.arr_size(t) == 0 || self.has_uninit_slots(sub)));
        }
        match &self.ast.types[t].kind {
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                self.any_field(t, |cg, ft| cg.has_uninit_slots(ft))
            }
            TypeKind::Enum { varmode: true, .. } => false,
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let room = self.fixed_size(t) - self.tag_size(self.ast.enuminsts[ei].en);
                let en = self.ast.enuminsts[ei].en;
                self.any_field(t, |cg, ft| cg.has_uninit_slots(ft))
                    || (0..self.ast.enums[en].variants.len())
                        .any(|vi| self.variant_layout(ei, vi).size < room)
            }
            _ => false,
        }
    }

    pub fn has_rel_ref(&self, t: TypeId) -> bool {
        match arr_ksub(self.ast, t) {
            Some((ak, sub)) => {
                matches!(ak, ArrayKind::Fixed | ArrayKind::Limited) && self.has_rel_ref(sub)
            }
            None => match &self.ast.types[t].kind {
                TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
                TypeKind::Enum { varmode: true, .. } => false,
                _ => self.any_field(t, |cg, ft| cg.has_rel_ref(ft)),
            },
        }
    }

    pub fn is_flat_fixed(&self, t: TypeId) -> bool {
        match arr_ksub(self.ast, t) {
            Some((ak, sub)) => ak == ArrayKind::Fixed && self.is_flat_fixed(sub),
            None => match &self.ast.types[t].kind {
                TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                    !self.any_field(t, |cg, ft| !cg.is_flat_fixed(ft))
                }
                TypeKind::Enum { .. } => false,
                _ => self.is_fix(t) && !self.has_rel_ref(t),
            },
        }
    }

    pub fn has_self_rel_ref(&self, t: TypeId) -> bool {
        if has_self_rel(self.ast, t) {
            true
        } else if let Some(sub) = arr_sub(self.ast, t) {
            self.has_self_rel_ref(sub)
        } else {
            self.any_field(t, |cg, ft| cg.has_self_rel_ref(ft))
        }
    }

    pub fn no_self_rel_copy(&self, val: NodeId) {
        if let (Some(vd), NodeKind::Ident { .. }) =
            (self.ast.nodes[val].vdef, &self.ast.nodes[val].kind)
            && self.ast.vardefs[vd]
                .ty
                .is_some_and(|ty| self.has_self_rel_ref(ty))
        {
            let n = &self.ast.vardefs[vd].name;
            self.fail(self.ast.nodes[val].line, format!("internal error: {n} holds self-relative references and is not built where it is returned"));
        }
    }

    pub fn compute_rel_root_max(&mut self) {
        for vd in &self.ast.vardefs {
            if let Some(ty) = vd.ty
                && self.is_fix(ty)
                && self.has_rel_ref(ty)
            {
                self.relrootmax = self.relrootmax.max(self.fixed_size(ty));
            }
        }
    }

    pub fn emit_copy_elems(&mut self, stk: &str, elem: TypeId, src: &str, n: &str) {
        if self.is_fix(elem) {
            let (esz, top, cf) = (self.fixed_size(elem), self.top(stk), Self::copy_fn());
            self.l(format!("{cf}({top}, {src}, (size_t)(({n}) * {esz}));"));
            self.bump(stk, &format!("({n}) * {esz}"));
            return;
        }
        let (p, iv) = (self.t(), self.t());
        self.l(format!("const uint8_t *{p} = (const uint8_t *)({src});\nfor (int64_t {iv} = 0; {iv} < ({n}); {iv}++) {{"));
        self.ind += 1;
        let (sz, top, sx) = (self.t(), self.top(stk), self.size_x(elem, &p));
        self.l(format!(
            "int64_t {sz} = {sx};\nGS_MEMCPY({top}, {p}, (size_t){sz});"
        ));
        self.bump(stk, &sz);
        self.l(format!("{p} += {sz};"));
        self.ind -= 1;
        self.l("}");
    }

    pub fn gen_src_elems(&mut self, n: NodeId) -> SrcElems {
        if let NodeKind::StrLit { ref val, .. } = self.ast.nodes[n].kind {
            let val = val.clone();
            return SrcElems {
                elems: self.str_raw(&val),
                n: val.len().to_string(),
            };
        }
        let t = self.ast.nodes[n].expr_type.expect("expr_type missing");
        if is_slice(self.ast, t) {
            let x = self.gen_pure(n);
            return SrcElems {
                elems: format!("{x}.data"),
                n: format!("{x}.len"),
            };
        }
        assert!(is_arr(self.ast, t) || crate::ast::types::is_plain_ref(&self.ast.types[t]));
        let mut lv = self.gen_loc(n);
        if lv.t.is_some_and(|lvt| is_ref(self.ast, lvt)) {
            self.deref_loc(&mut lv);
        }
        if lv.t.is_some_and(|lvt| is_slice(self.ast, lvt)) {
            return SrcElems {
                elems: format!("{}.data", lv.s),
                n: format!("{}.len", lv.s),
            };
        }
        let v = self.array_view(&lv);
        let nn = self.t();
        self.l(format!("int64_t {nn} = {};", v.len));
        SrcElems {
            elems: v.elems,
            n: nn,
        }
    }

    pub fn gen_construct(&mut self, n: NodeId, stk: &str, want: Option<TypeId>, lenlv: &str) {
        let line = self.ast.nodes[n].line;
        if let Some(lv) = self.fillvalues.get(&n).cloned() {
            let tgt = want.or(lv.t).expect("target type missing");
            if crate::ast::types::is_rel_ref(&self.ast.types[tgt]) {
                let (gx, rv) = (self.gen_x(n), self.rel_value(n));
                self.emit_rel_store(stk, tgt, &gx, line, rv);
            } else if crate::ast::types::is_varint_t(&self.ast.types[tgt]) {
                let i64_t = self.ast.int_types[IntStorage::I64 as usize];
                let gxd = self.gen_xd(n, i64_t);
                self.emit_varint_store(stk, &gxd);
            } else if self.is_bytes_t(tgt) || self.is_resz(tgt) {
                self.construct_from_loc(lv, tgt, stk, lenlv, line);
            } else {
                let gxd = self.gen_xd(n, tgt);
                self.emit_val_store(stk, tgt, &gxd);
            }
            return;
        }
        if let Some(nd) = self.nrvo_bound_at(n, stk, lenlv) {
            self.emit_nrvo_finish(&nd);
            return;
        }
        let mut et = self.ast.nodes[n].expr_type.expect("expr_type missing");
        if crate::ast::types::is_varint_t(&self.ast.types[want.unwrap_or(et)]) {
            let i64_t = self.ast.int_types[IntStorage::I64 as usize];
            let gxd = self.gen_xd(n, i64_t);
            self.emit_varint_store(stk, &gxd);
            return;
        }
        if let Some(w) = want {
            if arr_match_same_sub(self.ast, self, w, et) {
                et = w;
            }
            if self.is_static_limited(w) && is_arr_or_slice(self.ast, et) && !self.t_eq(et, w) {
                et = w;
            }
            if self.needs_deref(self.ast.nodes[n].expr_type, Some(w)) {
                if self.is_bytes_t(w) {
                    let lv = self.gen_loc(n);
                    self.construct_from_loc(lv, w, stk, lenlv, line);
                } else {
                    let gxd = self.gen_xd(n, w);
                    self.emit_val_store(stk, w, &gxd);
                }
                return;
            }
        }
        if self.is_ctl(n) {
            self.gen_any(n, Dst::stack(stk, want, lenlv));
            return;
        }
        self.with_open_at(stk, |this| {
            if matches!(this.ast.nodes[n].kind, NodeKind::Call { .. })
                && call_bi(this.ast, n) == crate::builtins::BuiltinKind::Copy as i32
            {
                let arg0 = this.ast.first_arg(n).unwrap();
                let target = want.unwrap_or(et);
                let lv = this.gen_loc(arg0);
                if this.is_bytes_t(target) {
                    this.construct_from_loc(lv, target, stk, lenlv, line);
                } else {
                    let ld = this.load_loc(lv, target, line);
                    this.emit_val_store(stk, target, &ld);
                }
                return;
            }
            if let Some(w) = want
                && fix_arr_bytes(this.ast, this, w, et)
            {
                let gxd = this.gen_xd(n, et);
                let s = this.snapshot(et, &gxd);
                this.construct_from_loc(loc_val(s, Some(et)), w, stk, lenlv, line);
                return;
            }
            if matches!(this.ast.nodes[n].kind, NodeKind::Call { .. }) {
                if let Some(from) = this.adt_from(n) {
                    let d = Dst::stack(stk, Some(et), lenlv);
                    this.gen_adt_adapted(from, et, &d, line, |cg, dst| {
                        cg.gen_call_as(n, from, dst)
                    });
                    return;
                }
                this.construct_call(n, et, stk, want, lenlv);
                return;
            }
            if let Some(w) = want
                && crate::ast::types::is_rel_ref(&this.ast.types[w])
                && is_ref(this.ast, et)
            {
                let (gx, rf) = (this.gen_x(n), this.rel_value(n));
                this.emit_rel_store(stk, w, &gx, line, rf);
                return;
            }
            if !this.is_bytes_t(et) {
                if is_agg_lit(this.ast, n) && this.has_rel_ref(et) {
                    this.with_cons_region(stk, |cg| cg.fixed_lit_at_stk(n, stk));
                    return;
                }
                let gxd = this.gen_xd(n, et);
                this.emit_val_store(stk, et, &gxd);
                return;
            }
            if matches!(this.ast.nodes[n].kind, NodeKind::NullLit) {
                let top = this.top(stk);
                if matches!(
                    this.ast.types[et].kind,
                    TypeKind::Ref {
                        len_storage: Some(IntStorage::Varint),
                        ..
                    }
                ) {
                    this.l(format!("*{top} = 0;"));
                    this.bump(stk, "1");
                } else {
                    let sz = this.fixed_size(et);
                    this.l(format!("GS_MEMZERO({top}, {sz});"));
                    this.bump(stk, &sz.to_string());
                }
                return;
            }
            if let NodeKind::StrLit { val, .. } = &this.ast.nodes[n].kind {
                assert!(is_arr(this.ast, et));
                let val = val.clone();
                let vlen = val.len();
                this.emit_array_count(stk, et, lenlv, &vlen.to_string(), false);
                if !val.is_empty() {
                    let (top, raw) = (this.top(stk), this.str_raw(&val));
                    this.l(format!("GS_MEMCPY({top}, {raw}, {vlen});"));
                    this.bump(stk, &vlen.to_string());
                }
                return;
            }
            if let NodeKind::ArrayLit { cap_expr, .. } = &this.ast.nodes[n].kind {
                let net = this.ast.nodes[n].expr_type;
                if cap_expr.is_none() || net.is_some_and(|at| this.t_eq(et, at)) {
                    this.with_cons_region(stk, |cg| cg.gen_array_lit(n, stk, lenlv, Some(et)));
                    return;
                }
            }
            if matches!(this.ast.nodes[n].kind, NodeKind::StructLit { .. }) {
                this.with_cons_region(stk, |cg| cg.gen_struct_lit(n, stk, lenlv));
                return;
            }
            if let (NodeKind::Dot { .. }, Some(vi)) =
                (&this.ast.nodes[n].kind, this.ast.nodes[n].variant)
            {
                let ei = this.ei_of(et);
                let tc = this.tag_const(ei, vi);
                this.emit_val_store_tag(stk, this.tag_store(this.ast.enuminsts[ei].en), &tc);
                if !lenlv.is_empty() {
                    this.l(format!("{lenlv} = 0;"));
                }
                return;
            }
            if is_slice_expr(this.ast, n) && is_arr(this.ast, et) {
                let sl_t = this.ast.slice_of(arr_sub(this.ast, et).unwrap(), line);
                let slv = loc_val(this.gen_slice(n, ""), Some(sl_t));
                this.gen_array_from_loc(slv, et, stk, line, lenlv);
                return;
            }
            let lv = this.gen_loc(n);
            this.construct_from_loc(lv, et, stk, lenlv, line);
        });
    }

    pub fn construct_from_loc(&mut self, lv: Loc, et: TypeId, stk: &str, lenlv: &str, ln: Line) {
        let mut lv = lv;
        let mut lvt = lv.t.expect("lv.t missing");
        if is_ref(self.ast, lvt) && !is_ref(self.ast, et) {
            self.deref_loc(&mut lv);
            lvt = lv.t.expect("lv.t missing");
        }
        if self.is_resz(et) {
            if is_slice(self.ast, lvt) && is_arr(self.ast, et) {
                self.gen_array_from_loc(lv, et, stk, ln, lenlv);
                return;
            }
            if is_arr(self.ast, lvt) || self.t_eq(lvt, et) {
                if self.t_eq(lvt, et) && !is_arr(self.ast, et) {
                    self.emit_rz_copy(lv, et, stk, lenlv, ln);
                } else {
                    self.gen_array_from_loc(lv, et, stk, ln, lenlv);
                }
                return;
            }
            if matches!(self.ast.types[et].kind, TypeKind::Enum { .. }) && !self.is_resz(lvt) {
                self.gen_var_enum_from_loc(lv, et, stk);
                if !lenlv.is_empty() {
                    self.l(format!("{lenlv} = 0;"));
                }
                return;
            }
            fail_ty(self, ln, "unsupported resizable construction from", lvt);
        }
        if !lenlv.is_empty() && is_arr(self.ast, et) {
            self.gen_array_from_loc(lv, et, stk, ln, lenlv);
            return;
        }
        if self.t_eq(lvt, et) {
            assert!(!lv.val);
            let (sz, top, sx) = (self.t(), self.top(stk), self.size_x(et, &lv.s));
            let s = &lv.s;
            self.l(format!(
                "int64_t {sz} = {sx};\nGS_MEMCPY({top}, {s}, (size_t){sz});"
            ));
            self.bump(stk, &sz);
            return;
        }
        if is_arr(self.ast, et) {
            self.gen_array_from_loc(lv, et, stk, ln, lenlv);
            return;
        }
        if is_var_enum(self.ast, et) {
            self.gen_var_enum_from_loc(lv, et, stk);
            return;
        }
        fail_ty(self, ln, "unsupported construction adaptation to", et);
    }

    pub fn call_builds_at(&self, c: NodeId, rt: TypeId, et: TypeId, lenlv: &str) -> bool {
        if !is_arr(self.ast, rt) || !is_arr(self.ast, et) || self.t_eq(rt, et) {
            true
        } else if !lenlv.is_empty() {
            self.is_resz(rt) || is_var_arr(self.ast, rt)
        } else if self.is_resz(rt) {
            call_bi(self.ast, c) < 0 || is_var_arr(self.ast, et)
        } else {
            is_var_arr(self.ast, rt) && is_var_arr(self.ast, et)
        }
    }
}
