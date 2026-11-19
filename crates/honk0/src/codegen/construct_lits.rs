use crate::ast::decls::empty_layout;
use crate::ast::*;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

fn last_real_field(fields: &[Field]) -> Option<usize> {
    fields.iter().rposition(|f| !f.is_pad)
}

fn init_for(ast: &Ast, sl: NodeId, field_idx: usize) -> Option<NodeId> {
    let node = &ast.nodes[sl];
    if let NodeKind::StructLit { inits, .. } = &node.kind {
        for (k, &fi) in node.field_indices.iter().enumerate() {
            if fi == field_idx {
                return inits.get(k).map(|i| i.val);
            }
        }
    }
    None
}

fn gap(cg: &mut CodeGen, stk: &str, bytes: i64) {
    if bytes > 0 {
        let top = cg.top(stk);
        cg.l(format!("GS_MEMZERO({top}, {bytes});"));
        cg.bump(stk, &bytes.to_string());
    }
}

fn emit_f(
    cg: &mut CodeGen,
    init: Option<NodeId>,
    ft: TypeId,
    fieldoff: i64,
    stk: &str,
    et: TypeId,
    line: Line,
) {
    let Some(init) = init else {
        let sz = cg.fixed_size(ft);
        gap(cg, stk, sz);
        return;
    };
    if cg.is_rel_ref(ft) {
        if matches!(cg.ast.nodes[init].kind, NodeKind::SelfRef) {
            cg.emit_rel_self_store(stk, ft, fieldoff, line);
        } else {
            let mut f = cg.rel_value(init);
            f.apart = cg.rel_slot_apart(ft, et, fieldoff);
            let val = cg.gen_x(init);
            cg.emit_rel_store(stk, ft, &val, line, f);
        }
        return;
    }
    if matches!(
        cg.ast.nodes[init].kind,
        NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. }
    ) && cg.has_rel_ref(ft)
    {
        cg.fixed_lit_at_stk(init, stk);
        return;
    }
    if cg.has_rel_ref(ft) && cg.is_fix(ft) {
        cg.gen_construct(init, stk, Some(ft), "");
        return;
    }
    let val = cg.gen_x(init);
    cg.emit_val_store(stk, ft, &val);
}

fn emit_fixed_fields(
    cg: &mut CodeGen,
    fields: &[Field],
    ftypes: &[Option<TypeId>],
    lo: &Layout,
    (total, base): (i64, i64),
    (sl, stk): (NodeId, &str),
    (et, line): (TypeId, Line),
) {
    let mut cur = 0;
    for (i, field) in fields.iter().enumerate() {
        if field.is_pad {
            continue;
        }
        gap(cg, stk, lo.offs[i] - cur);
        cur = lo.offs[i];
        let init = init_for(cg.ast, sl, i);
        let ft = ftypes[i].unwrap();
        emit_f(cg, init, ft, base + lo.offs[i], stk, et, line);
        cur += cg.fixed_size(ft);
    }
    gap(cg, stk, total - cur);
}

impl<'a> CodeGen<'a> {
    pub fn fixed_lit_at_stk(&mut self, n: NodeId, stk: &str) {
        let line = self.ast.nodes[n].line;
        let et = self.ast.nodes[n].expr_type.unwrap();
        if let NodeKind::ArrayLit {
            elems, fill_val, ..
        } = self.ast.nodes[n].kind.clone()
        {
            let elem = self.ast.types[et].array_sub().expect("an array");
            let count = self.lit_count(n);
            let is_limited = matches!(
                self.ast.types[et].kind,
                TypeKind::Array {
                    akind: ArrayKind::Limited,
                    ..
                }
            );
            if is_limited {
                let ls = self.len_store(et);
                self.emit_len_store(stk, ls, &count.to_string());
            }
            if let Some(fill_val) = fill_val {
                self.with_fill_scope(fill_val, elem, |cg| {
                    let iv = cg.t();
                    cg.l(format!("for (int64_t {iv} = 0; {iv} < {count}; {iv}++) {{"));
                    cg.ind += 1;
                    cg.push_sc(SC_PLAIN);
                    emit_f(cg, Some(fill_val), elem, 0, stk, et, line);
                    cg.pop_sc();
                    cg.ind -= 1;
                    cg.l("}");
                });
            } else {
                for e in elems {
                    emit_f(self, Some(e), elem, 0, stk, et, line);
                }
            }
            if is_limited {
                let rem = (self.arr_size(et) - count) * self.fixed_size(elem);
                gap(self, stk, rem);
            }
            return;
        }

        if matches!(self.ast.types[et].kind, TypeKind::Struct { .. }) {
            let si = self.si(et);
            let st = self.ast.structinsts[si].st;
            let fields = self.ast.structs[st].fields.clone();
            let ftypes = self.ast.structinsts[si].ftypes.clone();
            let lo = self.struct_layout(si);
            emit_fixed_fields(
                self,
                &fields,
                &ftypes,
                &lo,
                (lo.size, 0),
                (n, stk),
                (et, line),
            );
            return;
        }
        if matches!(self.ast.types[et].kind, TypeKind::Variant { .. }) {
            let vi = match &self.ast.types[et].kind {
                TypeKind::Variant { variant, .. } => variant.expect("variant missing"),
                _ => unreachable!(),
            };
            let ei = self.ei_var(et);
            let en = self.ast.enuminsts[ei].en;
            let fields = self.ast.enums[en].variants[vi].fields.clone();
            let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            let lo = self.variant_layout(ei, vi);
            emit_fixed_fields(
                self,
                &fields,
                &ftypes,
                &lo,
                (lo.size, 0),
                (n, stk),
                (et, line),
            );
            return;
        }
        let ei = self.ei_of(et);
        let en = self.ast.enuminsts[ei].en;
        let vi = self.ast.nodes[n].variant.expect("variant missing");
        let ts = self.tag_store(en);
        let tc = self.tag_const(ei, vi);
        self.emit_val_store_tag(stk, ts, &tc);
        let lo = self.variant_layout(ei, vi);
        let tag_sz = self.tag_size(en);
        let fields = self.ast.enums[en].variants[vi].fields.clone();
        let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
        emit_fixed_fields(
            self,
            &fields,
            &ftypes,
            &lo,
            (lo.size, tag_sz),
            (n, stk),
            (et, line),
        );
        let gap_sz = self.fixed_size(et) - tag_sz - lo.size;
        gap(self, stk, gap_sz);
    }

    pub fn fixed_lit_at(&mut self, n: NodeId, dst: &str) {
        let p = self.t();
        let et = self.ast.nodes[n].expr_type.unwrap();
        let ct = self.ct(et, true);
        self.l(format!("{ct} *{p} = &{dst};"));
        self.fixed_lit_at_lv(n, &format!("(*{p})"), true);
    }

    pub fn fixed_lit_at_lv(&mut self, n: NodeId, base: &str, inroot: bool) {
        if matches!(self.ast.nodes[n].kind, NodeKind::ArrayLit { .. }) {
            self.fixed_array_lit_at(n, base, inroot);
            return;
        }
        self.struct_lit_at(n, base, inroot);
    }

    pub fn fixed_array_lit_at(&mut self, al: NodeId, base: &str, inroot: bool) {
        let et = self.ast.nodes[al].expr_type.unwrap();
        let elem = self.ast.types[et].array_sub().expect("an array");
        let rel = self.is_rel_ref(elem);
        let count = self.lit_count(al);
        let is_limited = matches!(
            self.ast.types[et].kind,
            TypeKind::Array {
                akind: ArrayKind::Limited,
                ..
            }
        );
        if is_limited {
            self.l(format!("{base}.len = {count};"));
        }
        let line = self.ast.nodes[al].line;
        let (fill_val, elems) = match &self.ast.nodes[al].kind {
            NodeKind::ArrayLit {
                fill_val, elems, ..
            } => (*fill_val, elems.clone()),
            _ => unreachable!(),
        };
        if let Some(fill_val) = fill_val {
            if !self.has_rel_ref(elem)
                && let Some(byte) = self.uniform_fill_byte(fill_val, elem)
            {
                self.l(format!(
                    "memset({base}.e, {byte}, {count} * sizeof({base}.e[0]));"
                ));
                return;
            }
            self.with_fill_scope(fill_val, elem, |cg| {
                let per_elem = cg.has_rel_ref(elem);
                let fv = if per_elem {
                    String::new()
                } else {
                    cg.gen_xd(fill_val, elem)
                };
                let iv = cg.t();
                cg.l(format!("for (int64_t {iv} = 0; {iv} < {count}; {iv}++) {{"));
                cg.ind += 1;
                let path = format!("{base}.e[{iv}]");
                cg.push_sc(SC_PLAIN);
                if per_elem {
                    if rel {
                        let gx = cg.gen_x(fill_val);
                        let rf = cg.rel_value(fill_val);
                        cg.emit_rel_store_at(
                            &format!("(uint8_t *)&{path}"),
                            elem,
                            &gx,
                            line,
                            inroot,
                            rf,
                        );
                    } else {
                        cg.gen_any(fill_val, Dst::lvalue(&path, Some(elem)));
                    }
                } else {
                    cg.l(format!("{path} = {fv};"));
                }
                cg.pop_sc();
                cg.ind -= 1;
                cg.l("}");
            });
            return;
        }
        for (i, e) in elems.iter().enumerate() {
            let path = format!("{base}.e[{i}]");
            if rel {
                let gx = self.gen_x(*e);
                let rf = self.rel_value(*e);
                self.emit_rel_store_at(&format!("(uint8_t *)&{path}"), elem, &gx, line, inroot, rf);
            } else {
                self.gen_any(*e, Dst::lvalue(&path, Some(elem)));
            }
        }
    }

    fn emit_field_set(
        &mut self,
        b: &str,
        fields: &[Field],
        ftypes: &[Option<TypeId>],
        (lo, baseoff): (&Layout, i64),
        (sl, et): (NodeId, TypeId),
        (line, inroot): (Line, bool),
    ) {
        for (i, field) in fields.iter().enumerate() {
            if field.is_pad {
                continue;
            }
            let init = init_for(self.ast, sl, i);
            let ft = ftypes[i].unwrap();
            let fname = Self::sanitize(&field.name);
            let path = format!("{b}.{fname}");
            let Some(init) = init else {
                self.l(format!("GS_MEMZERO(&{path}, sizeof({path}));"));
                continue;
            };
            if self.is_rel_ref(ft) {
                if matches!(self.ast.nodes[init].kind, NodeKind::SelfRef) {
                    let off = baseoff + lo.offs[i];
                    self.emit_rel_self_at(&format!("(uint8_t *)&{path}"), ft, off, line);
                } else {
                    let mut f = self.rel_value(init);
                    f.apart = self.rel_slot_apart(ft, et, baseoff + lo.offs[i]);
                    let gx = self.gen_x(init);
                    self.emit_rel_store_at(
                        &format!("(uint8_t *)&{path}"),
                        ft,
                        &gx,
                        line,
                        inroot,
                        f,
                    );
                }
                continue;
            }
            self.gen_any(init, Dst::lvalue(&path, Some(ft)));
        }
    }

    pub fn struct_lit_at(&mut self, sl: NodeId, base: &str, inroot: bool) {
        let et = self.ast.nodes[sl].expr_type.unwrap();
        if self.zero_default_value(sl, et) {
            self.emit_default_into(base, et);
            return;
        }
        let line = self.ast.nodes[sl].line;
        if matches!(self.ast.types[et].kind, TypeKind::Struct { .. }) {
            let si = self.si(et);
            let st = self.ast.structinsts[si].st;
            let fields = self.ast.structs[st].fields.clone();
            let ftypes = self.ast.structinsts[si].ftypes.clone();
            let lo = self.struct_layout(si);
            self.emit_field_set(base, &fields, &ftypes, (&lo, 0), (sl, et), (line, inroot));
            return;
        }
        if matches!(self.ast.types[et].kind, TypeKind::Variant { .. }) {
            let vi = match &self.ast.types[et].kind {
                TypeKind::Variant { variant, .. } => variant.expect("variant missing"),
                _ => unreachable!(),
            };
            let ei = self.ei_var(et);
            let en = self.ast.enuminsts[ei].en;
            let fields = self.ast.enums[en].variants[vi].fields.clone();
            let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            if last_real_field(&fields).is_none() {
                self.l(format!("GS_MEMZERO(&{base}, sizeof({base}));"));
            }
            let lo = self.variant_layout(ei, vi);
            self.emit_field_set(base, &fields, &ftypes, (&lo, 0), (sl, et), (line, inroot));
            return;
        }
        let vi = self.ast.nodes[sl].variant.expect("variant missing");
        let ei = self.ei_of(et);
        let en = self.ast.enuminsts[ei].en;
        let tc = self.tag_const(ei, vi);
        self.l(format!("{base}.tag = {tc};"));
        let fields = self.ast.enums[en].variants[vi].fields.clone();
        if !empty_layout(&fields) {
            let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            let vname = Self::sanitize(&self.ast.enums[en].variants[vi].name);
            let sub_base = format!("{base}.u.v_{vname}");
            let lo = self.variant_layout(ei, vi);
            let tag_sz = self.tag_size(en);
            self.emit_field_set(
                &sub_base,
                &fields,
                &ftypes,
                (&lo, tag_sz),
                (sl, et),
                (line, inroot),
            );
        }
    }

    pub fn emit_val_store_tag(&mut self, stk: &str, ts: IntStorage, x: &str) {
        let ict = Self::int_ct(ts, true);
        let top = self.top(stk);
        self.l(format!("*({ict} *){top} = ({ict})({x});"));
        let sz = Self::int_size(ts);
        self.bump(stk, &sz.to_string());
    }

    pub fn gen_array_lit(&mut self, al: NodeId, stk: &str, lenlv: &str, as_ty: Option<TypeId>) {
        let et = as_ty.or(self.ast.nodes[al].expr_type).unwrap();
        let elem = self.ast.types[et].array_sub().expect("an array");
        let line = self.ast.nodes[al].line;
        let (cap_expr, fill_val, elems) = match &self.ast.nodes[al].kind {
            NodeKind::ArrayLit {
                cap_expr,
                fill_val,
                elems,
                ..
            } => (*cap_expr, *fill_val, elems.clone()),
            _ => unreachable!(),
        };
        if let Some(cap_expr) = cap_expr {
            let cv = self.gen_x(cap_expr);
            let t = self.t();
            self.l(format!("int64_t {t} = {cv};"));
            let loc = self.loc_args(line);
            self.l(format!(
                "if ({t} < 0 || {t} > (int64_t)UINT32_MAX) gs_checkfail(3, {t}, 0, 0, GS_E_CAPRANGE, {loc});"
            ));
            let top = self.top(stk);
            self.l(format!("*(gs_u32 *){top} = (uint32_t){t};"));
            self.l(format!("*(gs_u32 *)({top} + 4) = 0;"));
            let esz = self.fixed_size(elem);
            self.bump(stk, &format!("8 + {t} * {esz}"));
            return;
        }
        let count = self.lit_count(al);
        self.emit_array_count(stk, et, lenlv, &count.to_string(), false);
        if let Some(fill_val) = fill_val {
            self.with_fill_scope(fill_val, elem, |cg| {
                if crate::ast::types::is_varint_t(&cg.ast.types[elem]) {
                    let i64_t = cg.ast.int_types[IntStorage::I64 as usize];
                    let gxd = cg.gen_xd(fill_val, i64_t);
                    let fv = cg.snapshot(i64_t, &gxd);
                    let iv = cg.t();
                    cg.l(format!("for (int64_t {iv} = 0; {iv} < {count}; {iv}++) {{"));
                    cg.ind += 1;
                    cg.emit_varint_store(stk, &fv);
                    cg.ind -= 1;
                    cg.l("}");
                } else if cg.is_bytes_t(elem) || cg.has_rel_ref(elem) {
                    let iv = cg.t();
                    cg.l(format!("for (int64_t {iv} = 0; {iv} < {count}; {iv}++) {{"));
                    cg.ind += 1;
                    cg.push_sc(SC_PLAIN);
                    cg.gen_construct(fill_val, stk, Some(elem), "");
                    cg.pop_sc();
                    cg.ind -= 1;
                    cg.l("}");
                } else {
                    let fv = cg.gen_xd(fill_val, elem);
                    let iv = cg.t();
                    cg.l(format!("for (int64_t {iv} = 0; {iv} < {count}; {iv}++) {{"));
                    cg.ind += 1;
                    cg.emit_val_store(stk, elem, &fv);
                    cg.ind -= 1;
                    cg.l("}");
                }
            });
            return;
        }
        for e in elems {
            self.gen_construct(e, stk, Some(elem), "");
        }
    }

    pub fn has_self_init(&self, sl: NodeId) -> bool {
        if let NodeKind::StructLit { inits, .. } = &self.ast.nodes[sl].kind {
            inits
                .iter()
                .any(|fi| matches!(self.ast.nodes[fi.val].kind, NodeKind::SelfRef))
        } else {
            false
        }
    }

    pub fn gen_struct_lit(&mut self, sl: NodeId, stk: &str, lenlv: &str) {
        let et = self.ast.nodes[sl].expr_type.unwrap();
        let mut selfbase = String::new();
        if self.has_self_init(sl) {
            selfbase = self.t();
            let top = self.top(stk);
            self.l(format!("uint8_t *{selfbase} = {top};"));
        }
        if matches!(self.ast.types[et].kind, TypeKind::Enum { .. }) {
            let vi = self.ast.nodes[sl].variant.expect("variant missing");
            let ei = self.ei_of(et);
            let en = self.ast.enuminsts[ei].en;
            let ts = self.tag_store(en);
            let tc = self.tag_const(ei, vi);
            self.emit_val_store_tag(stk, ts, &tc);
            let vt = self.variant_type(et, vi);
            if !lenlv.is_empty() && self.is_fix(vt) {
                self.l(format!("{lenlv} = 0;"));
            }
            let fields = self.ast.enums[en].variants[vi].fields.clone();
            let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            self.gen_field_inits(sl, &fields, &ftypes, stk, lenlv, &selfbase);
            return;
        }
        if matches!(self.ast.types[et].kind, TypeKind::Variant { .. }) {
            let vi = match &self.ast.types[et].kind {
                TypeKind::Variant { variant, .. } => variant.expect("variant missing"),
                _ => unreachable!(),
            };
            let ei = self.ei_var(et);
            let en = self.ast.enuminsts[ei].en;
            let fields = self.ast.enums[en].variants[vi].fields.clone();
            let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            self.gen_field_inits(sl, &fields, &ftypes, stk, lenlv, &selfbase);
            return;
        }
        let si = self.si(et);
        if self.is_frame_obj(et) {
            self.gen_frame_obj_lit(sl, si, stk, lenlv);
            return;
        }
        let st = self.ast.structinsts[si].st;
        let fields = self.ast.structs[st].fields.clone();
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        self.gen_field_inits(sl, &fields, &ftypes, stk, lenlv, &selfbase);
    }

    pub fn gen_frame_obj_lit(&mut self, sl: NodeId, si: StructInstId, stk: &str, obj: &str) {
        assert!(!obj.is_empty());
        let st = self.ast.structinsts[si].st;
        let fields = self.ast.structs[st].fields.clone();
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        let line = self.ast.nodes[sl].line;
        for (i, field) in fields.iter().enumerate() {
            if field.is_pad {
                continue;
            }
            let init = init_for(self.ast, sl, i);
            let ft = ftypes[i].unwrap();
            let fname = Self::sanitize(&field.name);
            let flv = format!("{obj}.{fname}");
            if self.is_resz(ft) {
                let init = init.expect("resizable field must have init");
                if self.is_frame_obj(ft) {
                    self.gen_construct(init, stk, Some(ft), &flv);
                } else {
                    let top = self.top(stk);
                    self.l(format!("{flv}.base = {top};"));
                    self.l(format!("{flv}.len = 0;"));
                    self.gen_construct(init, stk, Some(ft), &format!("{flv}.len"));
                }
                continue;
            }
            if init.is_none() || matches!(self.ast.nodes[init.unwrap()].kind, NodeKind::NullLit) {
                self.l(format!("GS_MEMZERO(&{flv}, sizeof({flv}));"));
                continue;
            }
            let init = init.unwrap();
            if self.is_rel_ref(ft) {
                let gx = self.gen_x(init);
                let rv = self.rel_value(init);
                self.emit_rel_store_at(&format!("(uint8_t *)&{flv}"), ft, &gx, line, true, rv);
                continue;
            }
            self.gen_any(init, Dst::lvalue(&flv, Some(ft)));
        }
    }

    pub fn gen_field_inits(
        &mut self,
        sl: NodeId,
        fields: &[Field],
        ftypes: &[Option<TypeId>],
        stk: &str,
        lenlv: &str,
        selfbase: &str,
    ) {
        let line = self.ast.nodes[sl].line;
        for (i, field) in fields.iter().enumerate() {
            if field.is_pad {
                let n = if field.pad_size > 0 {
                    field.pad_size
                } else {
                    0
                };
                if n > 0 {
                    let top = self.top(stk);
                    self.l(format!("GS_MEMZERO({top}, {n});"));
                    self.bump(stk, &n.to_string());
                }
                continue;
            }
            let init = init_for(self.ast, sl, i);
            let ft = ftypes[i].unwrap();
            if self.is_rel_ref(ft) {
                if init.is_none() {
                    let ls = match &self.ast.types[ft].kind {
                        TypeKind::Ref { len_storage, .. } => *len_storage,
                        _ => None,
                    };
                    let top = self.top(stk);
                    if ls == Some(IntStorage::Varint) {
                        self.l(format!("*{top} = 0;"));
                        self.bump(stk, "1");
                    } else if let Some(ls) = ls {
                        let sz = Self::int_size(ls);
                        self.l(format!("GS_MEMZERO({top}, {sz});"));
                        self.bump(stk, &sz.to_string());
                    }
                    continue;
                }
                let init = init.unwrap();
                let rv = if matches!(self.ast.nodes[init].kind, NodeKind::SelfRef) {
                    // A pointee `E.V` is the variant's payload, past its tag
                    // (language §3.9).
                    match self.self_variant_tag(ft) {
                        Some(tag) => format!("((uint8_t *)({selfbase}) + {tag})"),
                        None => selfbase.to_string(),
                    }
                } else {
                    self.gen_x(init)
                };
                let rf = self.rel_value(init);
                self.emit_rel_store(stk, ft, &rv, line, rf);
                continue;
            }
            if init.is_none() {
                let sz = self.fixed_size(ft);
                let top = self.top(stk);
                self.l(format!("GS_MEMZERO({top}, {sz});"));
                self.bump(stk, &sz.to_string());
                continue;
            }
            let init = init.unwrap();
            let is_rz = self.is_resz(ft);
            if is_rz && self.is_frame_obj(ft) {
                self.gen_fo_as_bytes(init, stk, ft, lenlv);
            } else {
                let out_lenlv = if is_rz { lenlv } else { "" };
                self.gen_construct(init, stk, Some(ft), out_lenlv);
            }
        }
    }
}

impl CodeGen<'_> {
    /// A relative reference to a variant `E.V`: the size of `E`'s tag, which
    /// the referenced payload follows.
    fn self_variant_tag(&self, ft: TypeId) -> Option<i64> {
        let TypeKind::Ref { sub, .. } = self.ast.types[ft].kind else {
            return None;
        };
        let TypeKind::Variant { adt, .. } = self.ast.types[sub].kind else {
            return None;
        };
        let TypeKind::Enum { en, .. } = self.ast.types[adt].kind else {
            return None;
        };
        Some(self.tag_size(en))
    }
}
