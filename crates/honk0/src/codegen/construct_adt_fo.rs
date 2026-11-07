use crate::ast::*;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::IntStorage;

fn is_arr(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Array { .. })
}
fn is_arr_or_slice(ast: &Ast, t: TypeId) -> bool {
    matches!(
        ast.types[t].kind,
        TypeKind::Array { .. } | TypeKind::Slice { .. }
    )
}
fn arr_sub(ast: &Ast, t: TypeId) -> Option<TypeId> {
    match ast.types[t].kind {
        TypeKind::Array { sub, .. } => Some(sub),
        _ => None,
    }
}
fn sanitize(name: &str) -> String {
    let mut s = if name.is_empty() {
        "_".to_string()
    } else {
        name.replace('#', "_")
    };
    s.push_str("_g");
    s
}
fn last_real_field(fields: &[Field]) -> Option<usize> {
    fields.iter().rposition(|f| !f.is_pad)
}
fn has_rel_ref_any(cg: &CodeGen, t: TypeId) -> bool {
    match &cg.ast.types[t].kind {
        TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
        TypeKind::Struct { .. } | TypeKind::Variant { .. } | TypeKind::Enum { .. } => {
            cg.any_field(t, |cg2, ft| has_rel_ref_any(cg2, ft))
        }
        TypeKind::Array { sub, .. } => has_rel_ref_any(cg, *sub),
        _ => false,
    }
}

impl<'a> CodeGen<'a> {
    pub fn construct_call(
        &mut self,
        c: NodeId,
        et: TypeId,
        stk: &str,
        want: Option<TypeId>,
        lenlv: &str,
    ) {
        let line = self.ast.nodes[c].line;
        let (ci_builtin, rt0, fv_body) = match &self.ast.nodes[c].call_info {
            Some(ci) => (ci.builtin, ci.ret_types.first().copied(), ci.fv_body),
            None => (-1, None, None),
        };
        let delivered = fv_body.and_then(|fb| self.ast.nodes[fb].expr_type).or(rt0);
        if ci_builtin < 0
            && delivered.is_some_and(|d| self.needs_result_location(d) && self.t_eq(d, et))
        {
            let p = self.t();
            let ct = self.ct(et, true);
            let top = self.top(stk);
            self.l(format!("{ct} *{p} = ({ct} *){top};"));
            let sz = self.fixed_size(et);
            self.bump(stk, &sz.to_string());
            let d = Dst::lvalue(format!("(*{p})"), Some(et));
            self.emit_call(c, d, None);
            return;
        }
        let own = rt0.is_some_and(|r| {
            self.is_bytes_t(r) && (!self.is_bytes_t(et) || !self.call_builds_at(c, r, et, lenlv))
        });
        let d = match own {
            true => Dst::discard(),
            false => Dst::stack(stk, want, lenlv),
        };
        let rets = self.emit_call(c, d, None);
        if rets.is_empty() || self.is_void_t(Some(et)) {
            return;
        }
        let slot = want.unwrap_or(et);
        if crate::ast::types::is_rel_ref(&self.ast.types[slot]) {
            let v = self.call_val0(c, &rets[0], Some(slot));
            self.emit_rel_store(
                stk,
                slot,
                &v,
                line,
                RelFacts {
                    nonnull: false,
                    apart: false,
                },
            );
            return;
        }
        if let Some(r) = rt0
            && self.is_resz(r)
            && is_arr(self.ast, r)
            && lenlv.is_empty()
            && is_arr(self.ast, et)
            && !rets[0].is_empty()
        {
            let r0 = &rets[0];
            let lv = Loc {
                t: Some(r),
                s: format!("{r0}.base"),
                lenlv: format!("{r0}.len"),
                ..Default::default()
            };
            self.gen_array_from_loc(lv, et, stk, line, lenlv);
            return;
        }
        let fixarr = rt0.is_some_and(|r| self.is_fix(r) && is_arr_or_slice(self.ast, r));
        let plainref = rt0.is_some_and(|r| crate::ast::types::is_plain_ref(&self.ast.types[r]));
        if rt0.is_some() && self.is_bytes_t(et) && (plainref || fixarr || own) {
            let lv = self.call_res_loc(c, &rets[0]);
            self.construct_from_loc(lv, et, stk, lenlv, line);
            return;
        }
        if !self.is_bytes_t(et) {
            let v = self.call_val0(c, &rets[0], Some(et));
            self.emit_val_store(stk, et, &v);
        }
    }

    pub fn adt_from(&self, n: NodeId) -> Option<TypeId> {
        let et = self.ast.nodes[n].expr_type?;
        if !matches!(self.ast.types[et].kind, TypeKind::Enum { .. }) {
            return None;
        }
        let mut from: Option<TypeId> = None;
        match &self.ast.nodes[n].kind {
            NodeKind::Call { .. } => {
                if let Some(ci) = &self.ast.nodes[n].call_info {
                    if let Some(fb) = ci.fv_body {
                        from = self.ast.nodes[fb].expr_type;
                    } else if ci.builtin != crate::builtins::BuiltinKind::Copy as i32
                        && !ci.ret_types.is_empty()
                    {
                        from = Some(ci.ret_types[0]);
                    }
                }
            }
            NodeKind::InlineBlock { spec, .. } => {
                let rets = &self.ast.fnspecs[*spec].rets;
                if !rets.is_empty() {
                    from = Some(rets[0]);
                }
            }
            _ => {}
        }
        if let Some(f) = from
            && crate::ast::types::is_plain_ref(&self.ast.types[f])
            && let TypeKind::Ref { sub, .. } = self.ast.types[f].kind
        {
            from = Some(sub);
        }
        let f = from?;
        let is_adt = matches!(
            self.ast.types[f].kind,
            TypeKind::Variant { .. } | TypeKind::Enum { .. }
        );
        if !is_adt || self.t_eq(f, et) {
            return None;
        }
        Some(f)
    }

    pub fn gen_adt_adapted<F: FnOnce(&mut Self, &Dst)>(
        &mut self,
        from: TypeId,
        to: TypeId,
        d: &Dst,
        ln: Line,
        gen_fn: F,
    ) {
        if d.k == DstKind::Discard {
            gen_fn(self, d);
            return;
        }
        let to_varmode = match &self.ast.types[to].kind {
            TypeKind::Enum { varmode, .. } => *varmode,
            _ => false,
        };
        if to_varmode {
            assert!(d.k == DstKind::Stack);
            if matches!(self.ast.types[from].kind, TypeKind::Variant { .. }) {
                let d2 = self.variant_behind_tag(from, to, d);
                gen_fn(self, &d2);
                return;
            }
            let mut lvs = self.t();
            self.fixed_local(from, &mut lvs, "", false);
            let lv = Loc {
                t: Some(from),
                val: true,
                s: lvs.clone(),
                ..Default::default()
            };
            gen_fn(self, &Dst::lvalue(&lvs, Some(from)));
            self.gen_var_enum_from_loc(lv, to, &d.s);
            if !d.lenlv.is_empty() {
                let d_lenlv = &d.lenlv;
                self.l(format!("{d_lenlv} = 0;"));
            }
            return;
        }
        if matches!(self.ast.types[from].kind, TypeKind::Variant { .. })
            && self.needs_result_location(from)
        {
            let mut base = d.s.clone();
            if d.k == DstKind::Stack {
                let p = self.t();
                let ct = self.ct(to, true);
                let top = self.top(&d.s);
                self.l(format!("{ct} *{p} = ({ct} *){top};"));
                let sz = self.fixed_size(to);
                self.bump(&d.s, &sz.to_string());
                base = format!("(*{p})");
            }
            let ei = self.ei_of(to);
            let vi = match &self.ast.types[from].kind {
                TypeKind::Variant { variant, .. } => variant.expect("variant missing"),
                _ => unreachable!(),
            };
            let tc = self.tag_const(ei, vi);
            self.l(format!("{base}.tag = {tc};"));
            let vname = &self.ast.enums[self.ast.enuminsts[ei].en].variants[vi].name;
            let sname = sanitize(vname);
            gen_fn(
                self,
                &Dst::lvalue(format!("{base}.u.v_{sname}"), Some(from)),
            );
            return;
        }
        let mut lv = Loc {
            t: Some(from),
            ..Default::default()
        };
        if self.is_bytes_t(from) {
            let mut stk = String::new();
            lv.s = self.bytes_temp(&mut stk);
            lv.stk = stk.clone();
            gen_fn(self, &Dst::stack(&stk, Some(from), ""));
        } else {
            lv.val = true;
            let mut lvs = self.t();
            self.fixed_local(from, &mut lvs, "", false);
            lv.s = lvs.clone();
            gen_fn(self, &Dst::lvalue(&lvs, Some(from)));
        }
        let x = self.adapt_to_fixed(lv, to, ln);
        match d.k == DstKind::LValue {
            true => {
                let ds = &d.s;
                self.l(format!("{ds} = {x};"));
            }
            false => self.emit_val_store(&d.s, to, &x),
        }
    }

    pub fn variant_behind_tag(&mut self, from: TypeId, to: TypeId, d: &Dst) -> Dst {
        assert!(d.k == DstKind::Stack);
        let ei = self.ei_of(to);
        let en = self.ast.enuminsts[ei].en;
        let vi = match &self.ast.types[from].kind {
            TypeKind::Variant { variant, .. } => variant.expect("variant index missing"),
            _ => unreachable!(),
        };
        let ts = self.tag_store(en);
        let tc = self.tag_const(ei, vi);
        self.emit_val_store_tag(&d.s, ts, &tc);
        let rz = self.is_resz(from);
        if !d.lenlv.is_empty() && !rz {
            let d_lenlv = &d.lenlv;
            self.l(format!("{d_lenlv} = 0;"));
        }
        Dst::stack(&d.s, Some(from), if rz { &d.lenlv } else { "" })
    }

    pub fn gen_call_as(&mut self, c: NodeId, t: TypeId, d: &Dst) {
        if d.k == DstKind::Stack {
            self.construct_call(c, t, &d.s, d.t, &d.lenlv);
            return;
        }
        let rets = self.emit_call(c, d.clone(), None);
        if d.k != DstKind::LValue || rets.is_empty() {
            return;
        }
        let r0 = self.call_val0(c, &rets[0], Some(t));
        if r0 != d.s {
            let ds = &d.s;
            self.l(format!("{ds} = {r0};"));
        }
    }

    pub fn gen_array_from_loc(&mut self, lv: Loc, et: TypeId, stk: &str, ln: Line, lenlv: &str) {
        if self.is_static_limited(et) {
            assert!(lenlv.is_empty());
            let ad = self.adapt_to_fixed(lv, et, ln);
            self.emit_val_store(stk, et, &ad);
            return;
        }
        let v = self.array_view(&lv);
        let nn = self.t();
        let v_len = v.len;
        self.l(format!("int64_t {nn} = {v_len};"));
        self.emit_array_count(stk, et, lenlv, &nn, true);
        let sub = arr_sub(self.ast, et).expect("arr sub missing");
        self.emit_copy_elems(stk, sub, &v.elems, &nn);
    }

    pub fn emit_rz_copy(&mut self, mut lv: Loc, et: TypeId, stk: &str, lenlv: &str, ln: Line) {
        assert!(!lenlv.is_empty());
        if self.is_frame_obj(et) {
            if !lv.val {
                lv = self.fo_view(&lv);
            }
            let src = self.t();
            let ct = self.ct(et, false);
            let lvs = &lv.s;
            self.l(format!("{ct} {src} = {lvs};\n{lenlv} = {src};"));
            let dh = self.fo_tail_hdr(et, lenlv);
            let sh = self.fo_tail_hdr(et, &src);
            let top = self.top(stk);
            self.l(format!("{dh}.base = {top};"));
            let sub = arr_sub(self.ast, self.fo_tail_arr(et)).expect("tail sub missing");
            self.emit_copy_elems(stk, sub, &format!("{sh}.base"), &format!("{sh}.len"));
            return;
        }
        if matches!(self.ast.types[et].kind, TypeKind::Enum { .. }) {
            let (lvs, llen) = (lv.s.clone(), lv.lenlv.clone());
            if self.emit_rz_enum_copy(et, (&lvs, &llen), stk, lenlv) {
                return;
            }
        }
        let shape = self.rz_shape(et).or_else(|| self.rz_variant_shape(et));
        let Some((prefix, elem)) = shape else {
            self.fail(
                ln,
                "copying this resizable value is unsupported (variable-size prefix)",
            );
        };
        let len = self.t();
        let llen = &lv.lenlv;
        self.l(format!("int64_t {len} = {llen};"));
        if prefix != 0 {
            let top = self.top(stk);
            let lvs = &lv.s;
            self.l(format!("GS_MEMCPY({top}, {lvs}, {prefix});"));
            self.bump(stk, &prefix.to_string());
        }
        let lvs = &lv.s;
        self.emit_copy_elems(stk, elem, &format!("({lvs}) + {prefix}"), &len);
        self.l(format!("{lenlv} = {len};"));
    }

    pub fn fo_bytes(&mut self, t: TypeId, obj: &str, p: &str, tobytes: bool) {
        let si = self.si(t);
        let st_id = self.ast.structinsts[si].st;
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        let fields = self.ast.structs[st_id].fields.clone();
        let mut off = 0i64;
        for i in 0..fields.len() {
            let at = match off != 0 {
                true => format!("({p} + {off})"),
                false => p.to_string(),
            };
            if fields[i].is_pad {
                if fields[i].pad_size > 0 {
                    if tobytes {
                        let psz = fields[i].pad_size;
                        self.l(format!("GS_MEMZERO({at}, {psz});"));
                    }
                    off += fields[i].pad_size;
                }
                continue;
            }
            let ft = ftypes[i].expect("field type missing");
            let sname = sanitize(&fields[i].name);
            let flv = format!("{obj}.{sname}");
            if self.is_resz(ft) {
                if self.is_frame_obj(ft) {
                    self.fo_bytes(ft, &flv, &at, tobytes);
                }
                return;
            }
            let ct = self.ct(ft, true);
            match tobytes {
                true => self.l(format!("*({ct} *){at} = {flv};")),
                false => self.l(format!("{flv} = *({ct} *){at};")),
            }
            off += self.fixed_size(ft);
        }
    }

    pub fn fo_view(&mut self, lv: &Loc) -> Loc {
        let lvt = lv.t.expect("lv.t missing");
        assert!(!lv.val && !lv.lenlv.is_empty());
        let rs = self.t();
        let ct = self.ct(lvt, false);
        self.l(format!("{ct} {rs};"));
        self.fo_bytes(lvt, &rs, &lv.s, false);
        let th = self.fo_tail_hdr(lvt, &rs);
        let pre = self.fo_bytes_prefix(lvt);
        let lvs = &lv.s;
        self.l(format!("{th}.base = ({lvs}) + {pre};"));
        let llen = &lv.lenlv;
        self.l(format!("{th}.len = {llen};"));
        Loc {
            t: Some(lvt),
            val: true,
            s: rs,
            ..Default::default()
        }
    }

    pub fn gen_fo_as_bytes(&mut self, n: NodeId, stk: &str, t: TypeId, lenlv: &str) {
        self.with_open_at(stk, |this| {
            if matches!(this.ast.nodes[n].kind, NodeKind::StructLit { .. })
                && this.ast.nodes[n]
                    .expr_type
                    .is_some_and(|et| this.t_eq(et, t))
                && !this.fillvalues.contains_key(&n)
            {
                let si = this.si(t);
                let st = &this.ast.structinsts[si];
                let fields = this.ast.structs[st.st].fields.clone();
                let ftypes = st.ftypes.clone();
                this.gen_field_inits(n, &fields, &ftypes, stk, lenlv, "");
                return;
            }
            let pre = this.fo_bytes_prefix(t);
            let mut p = String::new();
            if pre != 0 {
                p = this.t();
                let top = this.top(stk);
                this.l(format!("uint8_t *{p} = {top};"));
                this.bump(stk, &pre.to_string());
            }
            let h = this.t();
            let ct = this.ct(t, false);
            this.l(format!("{ct} {h};"));
            this.gen_construct(n, stk, Some(t), &h);
            if pre != 0 {
                this.fo_bytes(t, &h, &p, true);
            }
            let th = this.fo_tail_hdr(t, &h);
            this.l(format!("{lenlv} = {th}.len;"));
        });
    }

    pub fn rz_shape(&self, t: TypeId) -> Option<(i64, TypeId)> {
        match &self.ast.types[t].kind {
            TypeKind::Array { sub, .. } => Some((0, *sub)),
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                let st = &self.ast.structinsts[si];
                let sdef = &self.ast.structs[st.st];
                let last = last_real_field(&sdef.fields)?;
                let pre = &sdef.fields[..last];
                let pret = &st.ftypes[..last];
                for &ft in pret {
                    if let Some(ft) = ft
                        && !self.is_fix(ft)
                    {
                        return None;
                    }
                }
                let lo = self.layout_fields(pre, pret);
                let last_t = st.ftypes[last]?;
                let (sub, elem) = self.rz_shape(last_t)?;
                Some((lo.size + sub, elem))
            }
            _ => None,
        }
    }

    pub fn gen_var_enum_from_loc(&mut self, lv: Loc, et: TypeId, stk: &str) {
        let ei = self.ei_of(et);
        let en = self.ast.enuminsts[ei].en;
        let ts = self.tag_store(en);
        let lvt = lv.t.expect("lv.t missing");
        if matches!(self.ast.types[lvt].kind, TypeKind::Variant { .. }) {
            let vi = match &self.ast.types[lvt].kind {
                TypeKind::Variant { variant, .. } => variant.expect("variant index missing"),
                _ => unreachable!(),
            };
            let tc = self.tag_const(ei, vi);
            self.emit_val_store_tag(stk, ts, &tc);
            if !lv.val {
                let sz = self.t();
                let sx = self.size_x(lvt, &lv.s);
                let top = self.top(stk);
                let lvs = &lv.s;
                self.l(format!(
                    "int64_t {sz} = {sx};\nGS_MEMCPY({top}, {lvs}, (size_t){sz});"
                ));
                self.bump(stk, &sz);
            } else {
                self.emit_val_store(stk, lvt, &lv.s);
            }
            return;
        }
        let mut sv = self.t();
        self.fixed_local(lvt, &mut sv, &lv.s, false);
        self.emit_val_store_tag(stk, ts, &format!("(int64_t){sv}.tag"));
        self.l(format!("switch ({sv}.tag) {{"));
        let nvars = self.ast.enums[en].variants.len();
        for vi in 0..nvars {
            let psz = self.variant_layout(ei, vi).size;
            let tc = self.tag_const(ei, vi);
            self.l(format!("case {tc}:"));
            self.ind += 1;
            if psz != 0 {
                let top = self.top(stk);
                let vname = &self.ast.enums[en].variants[vi].name;
                let sname = sanitize(vname);
                self.l(format!("GS_MEMCPY({top}, &{sv}.u.v_{sname}, {psz});"));
                self.bump(stk, &psz.to_string());
            }
            self.l("break;");
            self.ind -= 1;
        }
        self.l("}");
    }

    pub fn freeze_fill(&mut self, n: NodeId, mut t: TypeId, added: &mut Vec<NodeId>) {
        if matches!(self.ast.nodes[n].kind, NodeKind::SelfRef) || self.fillvalues.contains_key(&n) {
            return;
        }
        if has_rel_ref_any(self, t) {
            if let NodeKind::StructLit { inits, .. } = &self.ast.nodes[n].kind {
                let ftypes: Vec<Option<TypeId>> = match &self.ast.types[t].kind {
                    TypeKind::Struct { .. } => {
                        let si = self.si(t);
                        self.ast.structinsts[si].ftypes.clone()
                    }
                    TypeKind::Variant { variant, .. } => {
                        let ei = self.ei_var(t);
                        let vi = variant.expect("variant missing");
                        self.ast.enuminsts[ei].vftypes[vi].clone()
                    }
                    TypeKind::Enum { .. } => {
                        let ei = self.ei_of(t);
                        let vi = self.ast.nodes[n]
                            .variant
                            .expect("struct lit variant missing");
                        self.ast.enuminsts[ei].vftypes[vi].clone()
                    }
                    _ => unreachable!(),
                };
                let indices = self.ast.nodes[n].field_indices.clone();
                let inits_clone = inits.clone();
                for i in 0..inits_clone.len() {
                    if let Some(ft) = ftypes[indices[i]] {
                        self.freeze_fill(inits_clone[i].val, ft, added);
                    }
                }
                return;
            }
            if let NodeKind::ArrayLit {
                elems,
                fill_val,
                cap_expr,
                ..
            } = &self.ast.nodes[n].kind
                && let Some(sub) = arr_sub(self.ast, t)
            {
                let cap = *cap_expr;
                let fv = *fill_val;
                let elems_clone = elems.clone();
                if let Some(c) = cap {
                    let i64_t = self.ast.int_types[IntStorage::I64 as usize];
                    self.freeze_fill(c, i64_t, added);
                }
                if let Some(f) = fv {
                    self.freeze_fill(f, sub, added);
                } else {
                    for e in elems_clone {
                        self.freeze_fill(e, sub, added);
                    }
                }
                return;
            }
        }
        if crate::ast::types::is_varint_t(&self.ast.types[t]) {
            t = self.ast.int_types[IntStorage::I64 as usize];
        }
        if crate::ast::types::is_rel_ref(&self.ast.types[t]) {
            let (sub, opt) = match &self.ast.types[t].kind {
                TypeKind::Ref { sub, optional, .. } => (*sub, *optional),
                _ => unreachable!(),
            };
            t = self.ast.ref_to(sub, self.ast.nodes[n].line, opt);
        }
        let mut lv = Loc {
            t: Some(t),
            ..Default::default()
        };
        if self.is_resz(t) {
            let mut stk = String::new();
            let h = self.rz_temp(t, &mut stk);
            let rz_len = self.rz_len_lv(t, &h);
            self.gen_any(n, Dst::stack(&stk, Some(t), &rz_len));
            lv = self.rz_temp_loc(t, &h, &stk);
        } else if self.is_bytes_t(t) {
            let mut stk = String::new();
            lv.s = self.bytes_temp(&mut stk);
            lv.stk = stk.clone();
            self.gen_construct(n, &stk, Some(t), "");
        } else {
            lv.val = true;
            let gxd = self.gen_xd(n, t);
            lv.s = self.snapshot(t, &gxd);
        }
        self.fillvalues.insert(n, lv);
        added.push(n);
    }

    pub fn ensure_from_channels(&mut self, t: FnSpecId) {
        use std::fmt::Write;
        if !self.fromemitted.insert(t) {
            return;
        }
        let (tid, rets) = (self.fromids[&t], self.ast.fnspecs[t].rets.clone());
        for (i, &rt) in rets.iter().enumerate() {
            if self.is_fix(rt) {
                let (ct, p) = (
                    self.ct(rt, true),
                    [" ", " *"][self.needs_result_location(rt) as usize],
                );
                let _ = writeln!(self.data, "static GS_TLS {ct}{p}gs_lret_{tid}_{i};");
            } else {
                let _ = writeln!(
                    self.data,
                    "static GS_TLS gs_stack *gs_fdst_{tid}_{i};\nstatic GS_TLS uint8_t *gs_fval_{tid}_{i};"
                );
                if self.is_resz(rt) {
                    let lt = if self.is_frame_obj(rt) {
                        self.ct(rt, true)
                    } else {
                        "int64_t".into()
                    };
                    let _ = writeln!(self.data, "static GS_TLS {lt} gs_lret_{tid}_{i};");
                }
            }
        }
    }

    pub fn call_val0(&mut self, c: NodeId, r0: &str, want: Option<TypeId>) -> String {
        let ci = self.ast.nodes[c].call_info.as_ref().unwrap();
        let (rt, et) = (
            ci.ret_types.first().copied(),
            want.or(self.ast.nodes[c].expr_type),
        );
        if ci.builtin == crate::builtins::BuiltinKind::Copy as i32 {
            return r0.to_string();
        }
        let st = rt.map(|r| self.un_plain_ref(r));
        if let (Some(st_val), Some(et_val)) = (st, et) {
            let (st_kind, et_kind) = (&self.ast.types[st_val].kind, &self.ast.types[et_val].kind);
            if self.is_static_limited(et_val)
                && matches!(st_kind, TypeKind::Array { .. } | TypeKind::Slice { .. })
                && !self.t_eq(st_val, et_val)
            {
                let lv = self.call_res_loc(c, r0);
                return self.adapt_to_fixed(lv, et_val, self.ast.nodes[c].line);
            }
            if matches!(st_kind, TypeKind::Array { .. })
                && matches!(et_kind, TypeKind::Slice { .. })
            {
                let mut lv = self.call_res_loc(c, r0);
                if lv.val && Some(st_val) == rt {
                    let mut tv = self.t();
                    self.fixed_local(rt.unwrap(), &mut tv, r0, false);
                    lv.s = tv;
                }
                return self.load_loc(lv, et_val, self.ast.nodes[c].line);
            }
        }
        if let (Some(rt_val), Some(et_val)) = (rt, et)
            && let TypeKind::Ref {
                sub,
                len_storage: None,
                ..
            } = self.ast.types[rt_val].kind
            && !matches!(
                self.ast.types[et_val].kind,
                TypeKind::Ref { .. } | TypeKind::Void
            )
        {
            return if self.is_varint_t(sub) {
                format!("gs_zig_read({r0})")
            } else if self.is_resz(sub) || self.is_bytes_t(sub) {
                r0.to_string()
            } else {
                self.pointee_lv(r0, sub)
            };
        }
        r0.to_string()
    }

    pub fn call_res_loc(&mut self, c: NodeId, r0: &str) -> Loc {
        let rt = self.ast.nodes[c].call_info.as_ref().unwrap().ret_types[0];
        if self.is_plain_ref(rt) {
            let sub = self.un_plain_ref(rt);
            return match () {
                _ if self.is_resz(sub) => self.fat_ref_loc(r0, sub),
                _ if self.is_bytes_t(sub) => self.bytes_loc(r0, sub, &Loc::default()),
                _ => Loc::val(sub, self.pointee_lv(r0, sub)),
            };
        }
        match () {
            _ if self.is_resz(rt) => self.rz_temp_loc(rt, r0, ""),
            _ if self.is_bytes_t(rt) => self.bytes_loc(r0, rt, &Loc::default()),
            _ => Loc::val(rt, r0.to_string()),
        }
    }
}
