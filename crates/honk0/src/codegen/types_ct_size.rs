use std::fmt::Write;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

impl<'a> CodeGen<'a> {
    pub fn emit_core_types(&mut self) {
        if self.corebuiltins {
            return;
        }
        self.corebuiltins = true;
        self.tdecls.push_str(
            "typedef struct { uint8_t *base; int64_t len; } gs_rhdr;\n\
             typedef struct { gs_rhdr *hdr; gs_stack *stk; } gs_rref;\n\
             typedef struct { gs_rhdr *hdr; gs_stack *stk; gs_rhdr *fl; gs_stack *flstk; } gs_pref;\n\n",
        );
        self.used.insert("gs_rhdr".to_string());
        self.used.insert("gs_rref".to_string());
        self.used.insert("gs_pref".to_string());
    }

    pub fn ct(&mut self, t: TypeId, unaligned: bool) -> String {
        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::PrimInt(s) => {
                assert!(*s != IntStorage::Varint);
                return Self::int_ct(*s, unaligned).to_string();
            }
            TypeKind::PrimFloat { is_f32 } => {
                return if *is_f32 {
                    if unaligned { "gs_f32" } else { "float" }
                } else if unaligned {
                    "gs_f64"
                } else {
                    "double"
                }
                .to_string();
            }
            TypeKind::PrimBool => return "uint8_t".to_string(),
            TypeKind::Void => return "void".to_string(),
            TypeKind::Ref {
                len_storage, sub, ..
            } => {
                let sub = *sub;
                if let Some(ls) = *len_storage {
                    assert!(ls != IntStorage::Varint);
                    return Self::int_ct(ls, unaligned).to_string();
                }
                self.emit_core_types();
                if self.is_resz(sub) {
                    return "gs_rref".to_string();
                }
                if !unaligned {
                    let sub_str = if self.is_bytes_t(sub) {
                        "uint8_t".to_string()
                    } else if self.struct_like(sub) {
                        self.name_ct(sub)
                    } else {
                        self.ct(sub, true)
                    };
                    return format!("{sub_str} *");
                }
                let name = self.name_ct(t);
                let m = self.mangle(t);
                if self.cdefined.insert(m) {
                    let sub_str = if self.is_bytes_t(sub) {
                        "uint8_t".to_string()
                    } else if self.struct_like(sub) {
                        self.name_ct(sub)
                    } else {
                        self.ct(sub, true)
                    };
                    let _ = writeln!(self.tdecls, "typedef {sub_str} *{name} GS_ALIGN1;");
                }
                return name;
            }
            _ => {}
        }

        let name = self.name_ct(t);
        let m = self.mangle(t);
        if self.cdefined.contains(&m) {
            return name;
        }

        if let TypeKind::Variant { adt, .. } = self.ast.types[t].kind {
            let ei = self.ei_var(t);
            if self.ast.enuminsts[ei].all_fixed {
                self.ct(adt, true);
                if self.cdefined.contains(&m) {
                    return name;
                }
            }
        }

        self.cdefined.insert(m);
        let mut d = String::new();

        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::Slice { sub } => {
                let sub = *sub;
                if self.struct_like(sub) && !self.is_bytes_t(sub) {
                    let sub_name = self.name_ct(sub);
                    let _ = writeln!(
                        self.tdecls,
                        "typedef struct {{ {sub_name} *data; int64_t len; }} {name};\n"
                    );
                    self.slicects.insert(name.clone());
                    self.ct(sub, true);
                    return name;
                }
                let e = if self.is_bytes_t(sub) {
                    "uint8_t".to_string()
                } else {
                    self.ct(sub, true)
                };
                let _ = writeln!(d, "typedef struct {{ {e} *data; int64_t len; }} {name};");
                self.slicects.insert(name.clone());
            }
            TypeKind::Array { akind, sub, .. } => {
                let sub = *sub;
                let e = self.ct(sub, false);
                if *akind == ArrayKind::Fixed {
                    let k = self.arr_size(t);
                    let _ = writeln!(
                        d,
                        "typedef struct {{ {e} e[{}]; }} {name};",
                        if k != 0 { k } else { 1 }
                    );
                } else {
                    assert!(*akind == ArrayKind::Limited && self.arr_size(t) >= 0);
                    let ls_str = Self::int_ct(self.len_store(t), false);
                    let k = self.arr_size(t);
                    let _ = writeln!(
                        d,
                        "typedef struct {{ {ls_str} len; {e} e[{}]; }} {name};",
                        if k != 0 { k } else { 1 }
                    );
                }
            }
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                let st = self.ast.structinsts[si].st;
                let _ = writeln!(d, "struct {name} {{");
                if Self::empty_layout(&self.ast.structs[st].fields) {
                    d.push_str("    uint8_t gs_empty;\n");
                } else if self.ast.structs[st].is_root {
                    let ln = self.ast.types[t].line;
                    let ftypes = self.ast.structinsts[si].ftypes.clone();
                    for (i, ft_opt) in ftypes.into_iter().enumerate() {
                        let Some(ft) = ft_opt else { continue };
                        let ref_ty = self.ast.ref_to(ft, ln, false);
                        let cty = self.ct(ref_ty, true);
                        let sname = Self::sanitize(&self.ast.structs[st].fields[i].name);
                        let _ = writeln!(d, "    {cty} {sname};");
                    }
                } else {
                    let fields = self.ast.structs[st].fields.clone();
                    let ftypes = self.ast.structinsts[si].ftypes.clone();
                    self.emit_c_fields(&mut d, &fields, &ftypes);
                }
                d.push_str("};\n");
            }
            TypeKind::Variant { .. } => {
                let ei = self.ei_var(t);
                let en = self.ast.enuminsts[ei].en;
                let vi = match self.ast.types[t].kind {
                    TypeKind::Variant {
                        variant: Some(vi), ..
                    } => vi,
                    TypeKind::Variant { ref name, .. } => self.ast.enums[en]
                        .find_variant(name)
                        .expect("variant not found"),
                    _ => unreachable!(),
                };
                let _ = writeln!(d, "struct {name} {{");
                if Self::empty_layout(&self.ast.enums[en].variants[vi].fields) {
                    d.push_str("    uint8_t gs_empty;\n");
                } else {
                    let fields = self.ast.enums[en].variants[vi].fields.clone();
                    let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
                    self.emit_c_fields(&mut d, &fields, &ftypes);
                }
                d.push_str("};\n");
            }
            TypeKind::Enum { varmode, .. } => {
                assert!(!*varmode);
                let ei = self.ei_of(t);
                let en = self.ast.enuminsts[ei].en;
                self.ensure_tag_enum(ei);
                let tag_store_ct = Self::int_ct(self.tag_store(en), false);
                let _ = writeln!(d, "struct {name} {{\n    {tag_store_ct} tag;");
                let mut members = String::new();
                for vi in 0..self.ast.enums[en].variants.len() {
                    if Self::empty_layout(&self.ast.enums[en].variants[vi].fields) {
                        continue;
                    }
                    let vt = self.variant_type(t, vi);
                    let vt_ct = self.ct(vt, true);
                    let vname = Self::sanitize(&self.ast.enums[en].variants[vi].name);
                    let _ = writeln!(members, "        {vt_ct} v_{vname};");
                }
                if !members.is_empty() {
                    let _ = writeln!(d, "    union {{\n{members}    }} u;");
                }
                d.push_str("};\n");
            }
            _ => unreachable!(),
        }

        self.tdecls.push_str(&d);
        self.tdecls.push('\n');
        name
    }

    pub fn struct_like(&self, t: TypeId) -> bool {
        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => true,
            TypeKind::Enum { varmode, .. } => !*varmode,
            _ => false,
        }
    }

    pub fn name_ct(&mut self, t: TypeId) -> String {
        let m = self.mangle(t);
        if let Some(name) = self.ctypes.get(&m) {
            return name.clone();
        }
        self.emit_core_types();
        let name = self.unique(m.clone());
        self.ctypes.insert(m, name.clone());
        if self.struct_like(t) {
            let _ = writeln!(self.tdecls, "typedef struct {name} {name};");
        }
        name
    }

    pub fn emit_c_fields(&mut self, d: &mut String, fields: &[Field], ftypes: &[Option<TypeId>]) {
        let mut n = fields.len();
        while n > 0 && ftypes[n - 1].is_some_and(|ft| self.is_resz(ft)) {
            n -= 1;
        }
        let pre = &fields[..n];
        let pret = &ftypes[..n];
        let lo = self.layout_fields(pre, pret);
        let mut npad = 0;
        for i in 0..n {
            let f = &fields[i];
            if f.is_pad {
                let next = if i + 1 < n { lo.offs[i + 1] } else { lo.size };
                let sz = next - lo.offs[i];
                if sz > 0 {
                    let _ = writeln!(d, "    uint8_t gs_pad{npad}[{sz}];");
                    npad += 1;
                }
                continue;
            }
            let ft = ftypes[i].expect("ftype missing");
            let cty = self.ct(ft, false);
            let sname = Self::sanitize(&f.name);
            let _ = writeln!(d, "    {cty} {sname};");
        }
        for i in n..fields.len() {
            self.emit_core_types();
            let ft = ftypes[i].expect("ftype missing");
            let rz = self.rz_ct(ft);
            let sname = Self::sanitize(&fields[i].name);
            let _ = writeln!(d, "    {rz} {sname};");
        }
    }

    pub fn ensure_tag_enum(&mut self, ei: EnumInstId) {
        if self.tagenums.contains(&ei) {
            return;
        }
        self.tagenums.insert(ei);
        let en = self.ast.enuminsts[ei].en;
        let mut raw = Self::sanitize_ns(&self.ast.enums[en].ns, &self.ast.enums[en].name);
        let args = self.ast.enuminsts[ei].args.clone();
        for a in args {
            let m = self.mangle(a);
            raw.push('_');
            raw.push_str(&m);
        }
        let mut base = raw.clone();
        let mut n = 1;
        while !self.tagbases.insert(base.clone()) {
            base = format!("{raw}_m{n}");
            n += 1;
        }
        self.tagprefix.insert(ei, base.clone());
        let mut d = String::from("enum {\n");
        for (vi, v) in self.ast.enums[en].variants.iter().enumerate() {
            let vname = Self::sanitize(&v.name);
            let _ = writeln!(d, "    {base}_{vname}_k = {vi},");
        }
        d.push_str("};\n\n");
        self.tdecls.push_str(&d);
    }

    pub fn tag_const(&mut self, ei: EnumInstId, vi: usize) -> String {
        self.ensure_tag_enum(ei);
        let en = self.ast.enuminsts[ei].en;
        let vname = Self::sanitize(&self.ast.enums[en].variants[vi].name);
        format!("{}_{vname}_k", self.tagprefix[&ei])
    }

    pub fn variant_type(&mut self, enumtype: TypeId, vi: usize) -> TypeId {
        let ei = self.ei_of(enumtype);
        let key = (ei, vi);
        if let Some(&tid) = self.varianttypes.get(&key) {
            return tid;
        }
        let line = self.ast.types[enumtype].line;
        let t = self.ast.variant_type_of(enumtype, vi, line);
        if let TypeKind::Variant { adt, .. } = self.ast.types[t].kind
            && adt != enumtype
            && let TypeKind::Enum { ref mut inst, .. } = self.ast.types[adt].kind
        {
            *inst = Some(ei);
        }
        self.varianttypes.insert(key, t);
        t
    }

    pub fn size_x(&mut self, t: TypeId, ptr: &str) -> String {
        if self.is_fix(t) {
            self.fixed_size(t).to_string()
        } else {
            let fn_name = self.size_fn(t);
            format!("{fn_name}({ptr})")
        }
    }

    pub fn size_fn(&mut self, t: TypeId) -> String {
        let m = self.mangle(t);
        let name = format!("gs_size_{m}");
        if self.sizefns.contains(&m) {
            return name;
        }
        self.sizefns.insert(m);
        let _ = writeln!(self.protos, "static int64_t {name}(const uint8_t *p);");
        let mut b =
            format!("static int64_t {name}(const uint8_t *p) {{\n    const uint8_t *q = p;\n");
        self.emit_size_walk(&mut b, t, "q");
        b.push_str("    return q - p;\n}\n\n");
        self.code.push_str(&b);
        name
    }

    pub fn emit_size_walk(&mut self, b: &mut String, t: TypeId, q: &str) {
        if self.is_fix(t) {
            let _ = writeln!(b, "    {q} += {};", self.fixed_size(t));
            return;
        }
        match self.ast.types[t].kind {
            TypeKind::PrimInt(IntStorage::Varint) => {
                let _ = writeln!(b, "    {q} += gs_uleb_size({q});");
            }
            TypeKind::Ref {
                len_storage: Some(IntStorage::Varint),
                ..
            } => {
                let _ = writeln!(b, "    {q} += gs_uleb_size({q});");
            }
            TypeKind::Array { akind, sub, .. } => match akind {
                ArrayKind::Var => {
                    let ls = self.len_store(t);
                    if ls == IntStorage::Varint {
                        let _ = writeln!(
                            b,
                            "    {{ int64_t n = GS_ULEB_READ({q}); {q} += GS_ULEB_SIZE({q});"
                        );
                    } else {
                        let ct = Self::int_ct(ls, true);
                        let sz = Self::int_size(ls);
                        let _ =
                            writeln!(b, "    {{ int64_t n = (int64_t)*({ct} *){q}; {q} += {sz};");
                    }
                    self.emit_size_elems(b, sub, q);
                    b.push_str("    }\n");
                }
                ArrayKind::Limited => {
                    let fsz = self.fixed_size(sub);
                    let _ = writeln!(b, "    {q} += 8 + (int64_t)*(gs_u32 *){q} * {fsz};");
                }
                _ => unreachable!(),
            },
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                for run in self.field_runs(t) {
                    for (i, f) in run.fields.iter().enumerate() {
                        if f.is_pad {
                            if f.pad_size > 0 {
                                let _ = writeln!(b, "    {q} += {};", f.pad_size);
                            }
                            continue;
                        }
                        let ft = run.ftypes[i].expect("ftype missing");
                        self.emit_size_walk(b, ft, q);
                    }
                }
            }
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = self.ast.enuminsts[ei].en;
                let ts = self.tag_size(en);
                let tag_store_ct = Self::int_ct(self.tag_store(en), true);
                let _ = writeln!(b, "    switch (*({tag_store_ct} *){q}) {{");
                for vi in 0..self.ast.enums[en].variants.len() {
                    let _ = writeln!(b, "    case {vi}: {{ {q} += {ts};");
                    let vt = self.variant_type(t, vi);
                    let mut inner = String::new();
                    self.emit_size_walk(&mut inner, vt, q);
                    b.push_str(&inner);
                    b.push_str("    } break;\n");
                }
                b.push_str("    }\n");
            }
            _ => unreachable!(),
        }
    }

    pub fn emit_size_elems(&mut self, b: &mut String, elem: TypeId, q: &str) {
        if self.is_fix(elem) {
            let fsz = self.fixed_size(elem);
            let _ = writeln!(b, "    {q} += n * {fsz};");
        } else {
            let sfn = self.size_fn(elem);
            let _ = writeln!(b, "    for (int64_t i = 0; i < n; i++) {q} += {sfn}({q});");
        }
    }

    pub fn min_bytes(&self, t: TypeId, zero: bool) -> i64 {
        if self.is_fix(t) {
            return self.fixed_size(t);
        }
        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::PrimInt(_) | TypeKind::Ref { .. } => 1,
            TypeKind::Array { akind, .. } => match akind {
                ArrayKind::Var => {
                    let ls = self.len_store(t);
                    if ls == IntStorage::Varint {
                        1
                    } else {
                        Self::int_size(ls)
                    }
                }
                ArrayKind::Limited => 8,
                _ => 0,
            },
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                let mut n = 0i64;
                for run in self.field_runs(t) {
                    for (i, f) in run.fields.iter().enumerate() {
                        if f.is_pad {
                            if f.pad_size > 0 {
                                n += f.pad_size;
                            }
                            continue;
                        }
                        let ft = run.ftypes[i].expect("ftype missing");
                        n += self.min_bytes(ft, zero);
                    }
                }
                n
            }
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = self.ast.enuminsts[ei].en;
                let ts = self.tag_size(en);
                let variant_min_bytes = |vi: usize, z: bool| -> i64 {
                    let mut n = 0i64;
                    for (i, f) in self.ast.enums[en].variants[vi].fields.iter().enumerate() {
                        if f.is_pad {
                            if f.pad_size > 0 {
                                n += f.pad_size;
                            }
                            continue;
                        }
                        if let Some(ft) = self.ast.enuminsts[ei].vftypes[vi][i] {
                            n += self.min_bytes(ft, z);
                        }
                    }
                    n
                };
                if zero {
                    return ts + variant_min_bytes(0, true);
                }
                let mut m = i64::MAX;
                for vi in 0..self.ast.enums[en].variants.len() {
                    m = m.min(variant_min_bytes(vi, false));
                }
                ts + m
            }
            _ => 0,
        }
    }

    pub fn has_rel_ref_any(&self, t: TypeId) -> bool {
        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::Ref {
                len_storage: Some(_),
                ..
            } => true,
            TypeKind::Array { sub, .. } => self.has_rel_ref_any(*sub),
            _ => self.any_field(t, |cg, ft| cg.has_rel_ref_any(ft)),
        }
    }

    pub fn needs_verify_walk(&self, t: TypeId) -> bool {
        if !self.is_fix(t) {
            return true;
        }
        let kind = self.ast.types[t].kind.clone();
        match &kind {
            TypeKind::PrimBool => true,
            TypeKind::PrimInt(_) => self.ast.types[t].ix.is_some(),
            TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
            TypeKind::Enum { .. } => true,
            TypeKind::Array { akind, sub, .. } => {
                *akind == ArrayKind::Limited || self.needs_verify_walk(*sub)
            }
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                self.any_field(t, |cg, ft| cg.needs_verify_walk(ft))
            }
            _ => false,
        }
    }

    pub fn v_need(b: &mut String, q: &str, bytes: &str) {
        let _ = writeln!(b, "    if (n - {q} < {bytes}) return -1;");
    }

    pub fn verify_fn(&mut self, elem: TypeId) -> String {
        let m = self.mangle(elem);
        let name = format!("gs_verify_{m}");
        if self.verifyfns.contains(&m) {
            return name;
        }
        self.verifyfns.insert(m);
        let _ = writeln!(
            self.protos,
            "static int64_t {name}(const uint8_t *p, int64_t n, uint8_t *bm);"
        );
        self.vtmpn = 0;
        let mut b = format!("static int64_t {name}(const uint8_t *p, int64_t n, uint8_t *bm) {{\n");
        if self.min_bytes(elem, false) <= 0 {
            b.push_str("    (void)p; (void)bm;\n    return n == 0 ? 0 : -1;\n}\n\n");
            self.code.push_str(&b);
            return name;
        }
        let fixed = self.is_fix(elem);
        let rel = self.has_rel_ref_any(elem);
        b.push_str("    const uint8_t *e = p + n;\n");
        b.push_str("    int64_t q = 0, cnt = 0;\n");
        b.push_str("    (void)e; (void)bm;\n");
        b.push_str("    while (q < n) {\n");
        if !fixed && rel {
            b.push_str("        GS_BM_SET(bm, q);\n");
        }
        self.emit_verify_walk(&mut b, elem, elem, "q", fixed && rel);
        b.push_str("        cnt++;\n    }\n");
        b.push_str("    if (q != n) return -1;\n");
        if !fixed && rel {
            b.push_str("    q = 0;\n    while (q < n) {\n");
            self.emit_verify_walk(&mut b, elem, elem, "q", true);
            b.push_str("    }\n");
        }
        b.push_str("    return cnt;\n}\n\n");
        self.code.push_str(&b);
        name
    }
}
