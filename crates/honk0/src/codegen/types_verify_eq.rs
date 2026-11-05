use std::fmt::Write;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;
use super::unused::mark_unused_params;

impl<'a> CodeGen<'a> {
    pub fn emit_verify_link(
        &mut self,
        b: &mut String,
        rt: TypeId,
        elem: TypeId,
        q: &str,
        off: &str,
    ) {
        let (v, pt) = (
            self.v_tmp(),
            match self.ast.types[rt].kind {
                TypeKind::Ref { sub, .. } => sub,
                _ => unreachable!(),
            },
        );
        let variant = matches!(self.ast.types[pt].kind, TypeKind::Variant { .. })
            && matches!(self.ast.types[elem].kind, TypeKind::Enum { .. });
        let (mut skip, mut vi, mut ts) = (0i64, 0usize, IntStorage::U8);
        if variant {
            let en = self.ast.enuminsts[self.ei_var(pt)].en;
            vi = match &self.ast.types[pt].kind {
                TypeKind::Variant {
                    variant: Some(v), ..
                } => *v,
                TypeKind::Variant { name, .. } => self.ast.enums[en].find_variant(name).unwrap(),
                _ => unreachable!(),
            };
            ts = self.tag_store(en);
            skip = Self::int_size(ts);
        }
        let g = match self.ast.types[rt].kind {
            TypeKind::Ref { optional: true, .. } => format!("if ({off} != 0) "),
            _ => "".into(),
        };
        let sk = if skip != 0 {
            format!(" - {skip}")
        } else {
            "".into()
        };
        let s_ck = if self.is_fix(elem) {
            format!("{v} % {}", self.fixed_size(elem).max(1))
        } else {
            format!("!GS_BM_GET(bm, {v})")
        };
        let v_ck = if variant {
            format!(
                " if (n - {v} < {skip} || *(const {} *)(p + {v}) != {vi}) return -1;",
                Self::int_ct(ts, true)
            )
        } else {
            "".into()
        };
        let _ = writeln!(
            b,
            "    {g}{{ int64_t {v} = {q}{sk}; if ({off} < -{v} || {off} >= n - {v}) {{ return -1; }} {v} += {off}; if ({s_ck}) {{ return -1; }}{v_ck} }}"
        );
    }

    pub fn emit_verify_fields(
        &mut self,
        b: &mut String,
        fields: &[Field],
        ftypes: &[Option<TypeId>],
        (lo, total): (Option<&Layout>, i64),
        elem: TypeId,
        (q, links): (&str, bool),
    ) {
        let start = lo.map(|_| self.v_tmp());
        if let Some(st) = &start {
            let _ = writeln!(b, "    int64_t {st} = {q};");
            Self::v_need(b, q, &total.to_string());
        }
        for (i, f) in fields.iter().enumerate() {
            if f.is_pad {
                if lo.is_none() && f.pad_size > 0 {
                    let _ = writeln!(b, "    {q} += {};", f.pad_size);
                }
            } else if lo.is_none() || self.needs_verify_walk(ftypes[i].unwrap()) {
                if let (Some(st), Some(lo)) = (&start, lo) {
                    let _ = writeln!(b, "    {q} = {st} + {};", lo.offs[i]);
                }
                self.emit_verify_walk(b, ftypes[i].unwrap(), elem, q, links);
            }
        }
        if let Some(st) = &start {
            let _ = writeln!(b, "    {q} = {st} + {total};");
        }
    }

    fn emit_verify_sub_loop(
        &mut self,
        b: &mut String,
        sub: TypeId,
        elem: TypeId,
        q: &str,
        links: bool,
        count: &str,
    ) {
        let i = self.v_tmp();
        let _ = writeln!(b, "        for (int64_t {i} = 0; {i} < {count}; {i}++) {{");
        self.emit_verify_walk(b, sub, elem, q, links);
        b.push_str("        }\n");
    }

    pub fn emit_verify_walk(
        &mut self,
        b: &mut String,
        t: TypeId,
        elem: TypeId,
        q: &str,
        links: bool,
    ) {
        if !self.needs_verify_walk(t) {
            let sz = self.fixed_size(t);
            if sz > 0 {
                Self::v_need(b, q, &sz.to_string());
                let _ = writeln!(b, "    {q} += {sz};");
            }
            return;
        }
        let kind = self.ast.types[t].kind.clone();
        match kind {
            TypeKind::PrimBool => {
                Self::v_need(b, q, "1");
                let _ = writeln!(b, "    if (p[{q}] > 1) return -1;\n    {q}++;");
            }
            TypeKind::PrimInt(s) => {
                let ix = self.ast.types[t].ix.clone();
                if let Some(ix) = ix {
                    let (sz, v, op) = (
                        Self::int_size(s),
                        self.v_tmp(),
                        if ix.upto { " > " } else { " >= " },
                    );
                    let (av, at) = (
                        ix.arr.unwrap(),
                        self.ast.vardefs[ix.arr.unwrap()].ty.unwrap(),
                    );
                    let gn = self.gnames.get(&av).unwrap_or(&self.ast.vardefs[av].name);
                    let glen = if self.is_frame_obj(at) {
                        gn.clone()
                    } else {
                        format!("{gn}.len")
                    };
                    Self::v_need(b, q, &sz.to_string());
                    let _ = writeln!(
                        b,
                        "    {{ {} {v}; GS_MEMCPY(&{v}, p + {q}, {sz}); if ((uint64_t){v}{op}(uint64_t){glen}) {{ return -1; }} {q} += {sz}; }}",
                        Self::int_ct(s, true)
                    );
                } else {
                    let v = self.v_tmp();
                    let _ = writeln!(
                        b,
                        "    {{ uint64_t {v}u; int64_t {v} = gs_uleb_check(p + {q}, e, &{v}u); if (!{v}) {{ return -1; }} {q} += {v}; }}"
                    );
                }
            }
            TypeKind::Ref {
                len_storage: Some(w),
                ..
            } => {
                let v = self.v_tmp();
                let adv = if w == IntStorage::Varint {
                    if links {
                        let _ = writeln!(
                            b,
                            "    int64_t {v}o, {v}k = gs_zig_check(p + {q}, e, &{v}o); if (!{v}k) return -1;"
                        );
                    } else {
                        let _ = writeln!(
                            b,
                            "    uint64_t {v}u; int64_t {v}k = gs_uleb_check(p + {q}, e, &{v}u); if (!{v}k) {{ return -1; }} (void){v}u;"
                        );
                    }
                    format!("{v}k")
                } else {
                    let sz = Self::int_size(w);
                    let _ = writeln!(b, "    if (n - {q} < {sz}) return -1;");
                    if links {
                        let _ = writeln!(
                            b,
                            "    int64_t {v}o = (int64_t)*(const {} *)(p + {q});",
                            self.rel_ct(t)
                        );
                    }
                    sz.to_string()
                };
                if links {
                    self.emit_verify_link(b, t, elem, q, &format!("{v}o"));
                }
                let _ = writeln!(b, "    {q} += {adv};");
            }
            TypeKind::Array { akind, sub, .. } => match akind {
                ArrayKind::Fixed => {
                    let cnt = self.arr_size(t).to_string();
                    self.emit_verify_sub_loop(b, sub, elem, q, links, &cnt);
                }
                ArrayKind::Var => {
                    let (ls, v) = (self.len_store(t), self.v_tmp());
                    let _ = writeln!(b, "    {{\n        int64_t {v}n;");
                    if ls == IntStorage::Varint {
                        let _ = writeln!(
                            b,
                            "        uint64_t {v}u; int64_t {v}k = gs_uleb_check(p + {q}, e, &{v}u); if (!{v}k || {v}u > (uint64_t)INT64_MAX) {{ return -1; }} {v}n = (int64_t){v}u; {q} += {v}k;"
                        );
                    } else {
                        let (sz, ict) = (Self::int_size(ls), Self::int_ct(ls, true));
                        let _ = writeln!(
                            b,
                            "        if (n - {q} < {sz}) {{ return -1; }} {v}n = (int64_t)*(const {ict} *)(p + {q}); {q} += {sz};"
                        );
                    }
                    let min_b = self.min_bytes(sub, false).max(1);
                    let _ = writeln!(
                        b,
                        "        if ({v}n < 0 || {v}n > (n - {q}) / {min_b}) return -1;"
                    );
                    if !self.needs_verify_walk(sub) {
                        let _ = writeln!(b, "        {q} += {v}n * {};", self.fixed_size(sub));
                    } else {
                        let cnt = format!("{v}n");
                        self.emit_verify_sub_loop(b, sub, elem, q, links, &cnt);
                    }
                    b.push_str("    }\n");
                }
                ArrayKind::Limited => {
                    let (v, stat) = (self.v_tmp(), self.is_fix(t));
                    let _ = writeln!(b, "    {{\n        int64_t {v}s = {q}, {v}n;");
                    let sz_step = if stat {
                        let (fsz, asz) = (self.fixed_size(t), self.arr_size(t));
                        let (ict, isz) = (
                            Self::int_ct(self.len_store(t), true),
                            Self::int_size(self.len_store(t)),
                        );
                        let _ = writeln!(
                            b,
                            "        if (n - {q} < {fsz}) {{ return -1; }} {v}n = (int64_t)*(const {ict} *)(p + {q}); if ({v}n < 0 || {v}n > {asz}) {{ return -1; }} {q} += {isz};"
                        );
                        fsz.to_string()
                    } else {
                        let (fsz_sub, esz) = (self.fixed_size(sub), self.fixed_size(sub).max(1));
                        let _ = writeln!(
                            b,
                            "        int64_t {v}c; if (n - {q} < 8) {{ return -1; }} {v}c = (int64_t)*(const gs_u32 *)(p + {q}); {v}n = (int64_t)*(const gs_u32 *)(p + {q} + 4); if ({v}n > {v}c || {v}c > (n - {q} - 8) / {esz}) {{ return -1; }} {q} += 8;"
                        );
                        format!("8 + {v}c * {fsz_sub}")
                    };
                    if self.needs_verify_walk(sub) {
                        let cnt = format!("{v}n");
                        self.emit_verify_sub_loop(b, sub, elem, q, links, &cnt);
                    }
                    let _ = writeln!(b, "        {q} = {v}s + {sz_step};\n    }}");
                }
                _ => unreachable!(),
            },
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                let r = self.field_runs(t).into_iter().next().unwrap();
                let fix = self.is_fix(t);
                let lo = if fix {
                    Some(match r.key {
                        LayoutKey::Struct(si) => self.struct_layout(si),
                        LayoutKey::Variant(ei, vi) => self.variant_layout(ei, vi),
                    })
                } else {
                    None
                };
                let total = if fix { self.fixed_size(t) } else { 0 };
                self.emit_verify_fields(
                    b,
                    &r.fields,
                    &r.ftypes,
                    (lo.as_ref(), total),
                    elem,
                    (q, links),
                );
            }
            TypeKind::Enum { varmode, .. } => {
                let (ei, v) = (self.ei_of(t), self.v_tmp());
                let en = self.ast.enuminsts[ei].en;
                let (ts, nv, fix) = (
                    self.tag_size(en),
                    self.ast.enums[en].variants.len() as i64,
                    !varmode,
                );
                let start = if fix {
                    format!("int64_t {v}s = {q}; ")
                } else {
                    "".into()
                };
                let need_sz = if fix { self.fixed_size(t) } else { ts };
                let t_ct = Self::int_ct(self.tag_store(en), true);
                let _ = writeln!(
                    b,
                    "    {{ {start}if (n - {q} < {need_sz}) {{ return -1; }} int64_t {v}t = (int64_t)*(const {t_ct} *)(p + {q}); if ((uint64_t){v}t >= {nv}u) {{ return -1; }} {q} += {ts}; switch ({v}t) {{"
                );
                for i in 0..nv {
                    let vt = self.variant_type(t, i as usize);
                    let _ = writeln!(b, "        case {i}: {{");
                    if !fix || self.needs_verify_walk(vt) {
                        self.emit_verify_walk(b, vt, elem, q, links);
                    }
                    b.push_str("        } break;\n");
                }
                let end = if fix {
                    format!(" {q} = {v}s + {};", self.fixed_size(t))
                } else {
                    "".into()
                };
                let _ = writeln!(b, "        default: return -1; }}{end} }}");
            }
            _ => unreachable!(),
        }
    }

    pub fn has_field_defaults(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Struct { .. }
            | TypeKind::Variant { .. }
            | TypeKind::Enum { varmode: false, .. } => {
                let mut runs = self.field_runs(t);
                if matches!(self.ast.types[t].kind, TypeKind::Enum { .. }) {
                    runs.truncate(1);
                }
                runs.into_iter().any(|r| {
                    r.fields.iter().enumerate().any(|(i, f)| {
                        !f.is_pad
                            && (f.default_val.is_some()
                                || r.ftypes[i].is_some_and(|ft| self.has_field_defaults(ft)))
                    })
                })
            }
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                sub,
                ..
            } => self.arr_size(t) > 0 && self.has_field_defaults(*sub),
            _ => false,
        }
    }

    pub fn emit_default_into(&mut self, lv: &str, t: TypeId) {
        assert!(!self.has_field_defaults(t));
        self.l(format!("GS_MEMZERO(&{lv}, sizeof({lv}));"));
    }

    fn flat(&self, ft: TypeId) -> bool {
        self.is_fix(ft)
            && match &self.ast.types[ft].kind {
                TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool => true,
                TypeKind::Struct { .. } => self.ast.structinsts[self.si(ft)].flat,
                TypeKind::Array {
                    akind: ArrayKind::Fixed,
                    sub,
                    ..
                } => self.flat(*sub),
                _ => false,
            }
    }

    pub fn zero_default_value(&self, n: NodeId, t: TypeId) -> bool {
        if !self.flat(t) || self.has_field_defaults(t) {
            return false;
        }
        let node = &self.ast.nodes[n];
        if matches!(&node.call_info, Some(ci) if ci.builtin == crate::builtins::BuiltinKind::Default as i32 && ci.ret_types.len() == 1 && self.t_eq(ci.ret_types[0], t))
        {
            return true;
        }
        let NodeKind::StructLit { inits, .. } = &node.kind else {
            return false;
        };
        if !matches!(self.ast.types[t].kind, TypeKind::Struct { .. })
            || !self.t_eq(node.expr_type.unwrap_or(0), t)
        {
            return false;
        }
        let si = self.si(t);
        let ftypes = &self.ast.structinsts[si].ftypes;
        self.ast.structs[self.ast.structinsts[si].st]
            .fields
            .iter()
            .enumerate()
            .all(|(i, f)| {
                f.is_pad
                    || node
                        .field_indices
                        .iter()
                        .position(|&x| x == i)
                        .map(|p| inits[p].val)
                        .is_some_and(|init| self.zero_default_value(init, ftypes[i].unwrap()))
            })
    }

    pub fn bitwise_eq(&self, t: TypeId) -> bool {
        self.is_fix(t)
            && match &self.ast.types[t].kind {
                TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                    self.field_runs(t).into_iter().all(|r| {
                        r.fields
                            .iter()
                            .enumerate()
                            .all(|(i, f)| !f.is_pad && self.bitwise_eq(r.ftypes[i].unwrap()))
                    })
                }
                TypeKind::Enum { .. } | TypeKind::PrimFloat { .. } => false,
                TypeKind::Array { akind, sub, .. } => {
                    *akind != ArrayKind::Limited && self.bitwise_eq(*sub)
                }
                _ => true,
            }
    }

    pub fn scalar_eq(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool => true,
            TypeKind::Ref {
                len_storage: None, ..
            } => !self.is_fat_ref(t),
            _ => false,
        }
    }

    pub fn eq_scalars(&self, t: TypeId, cap: i64) -> i64 {
        match &self.ast.types[t].kind {
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                let mut n = 0i64;
                for run in self.field_runs(t) {
                    for (i, f) in run.fields.iter().enumerate() {
                        if n >= cap {
                            break;
                        }
                        if !f.is_pad {
                            n += self.eq_scalars(run.ftypes[i].unwrap(), cap - n);
                        }
                    }
                }
                n.min(cap)
            }
            TypeKind::Array { sub, .. } => {
                let per = self.eq_scalars(*sub, cap);
                let size = self.arr_size(t);
                if per != 0 && size > cap / per {
                    cap
                } else {
                    per * size
                }
            }
            _ => {
                let s = self.scalar_eq(t)
                    || (matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                        && self.is_fat_ref(t))
                    || matches!(self.ast.types[t].kind, TypeKind::Slice { sub } if !self.is_bytes_t(sub));
                if s { 1 } else { cap }
            }
        }
    }

    pub fn eq_x(&mut self, t: TypeId, a: &str, b: &str) -> String {
        if self.scalar_eq(t) {
            format!("({a} == {b})")
        } else if matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) && self.is_fat_ref(t) {
            format!("({a}.hdr == {b}.hdr)")
        } else if matches!(self.ast.types[t].kind, TypeKind::Slice { sub } if !self.is_bytes_t(sub))
        {
            format!("({a}.data == {b}.data && {a}.len == {b}.len)")
        } else if self.is_fix(t) && self.bitwise_eq(t) && self.eq_scalars(t, 5) > 4 {
            format!("(memcmp(&{a}, &{b}, {}) == 0)", self.fixed_size(t))
        } else {
            let (f, amp) = (self.eq_fn(t), if self.is_fix(t) { "&" } else { "" });
            format!("{f}({amp}{a}, {amp}{b})")
        }
    }

    pub fn eq_fn(&mut self, t: TypeId) -> String {
        let m = self.mangle(t);
        let name = format!("gs_eq_{m}");
        if !self.eqfns.insert(m) {
            return name;
        }
        let cty = if self.is_bytes_t(t) {
            "uint8_t".into()
        } else {
            self.ct(t, true)
        };
        let sig = format!("static uint8_t {name}(const {cty} *a, const {cty} *b)");
        let _ = writeln!(self.protos, "{sig};");
        let mut bo = String::new();
        if self.is_bytes_t(t) {
            self.emit_eq_bytes(&mut bo, t);
        } else {
            self.emit_eq_fixed(&mut bo, t);
        }
        let params = mark_unused_params(&format!("const {cty} *a, const {cty} *b"), &bo);
        let _ = write!(self.code, "static uint8_t {name}({params}) {{\n{bo}}}\n\n");
        name
    }

    pub fn emit_eq_fixed(&mut self, bo: &mut String, t: TypeId) {
        match &self.ast.types[t].kind {
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                for r in self.field_runs(t) {
                    for (i, f) in r.fields.iter().enumerate() {
                        if !f.is_pad {
                            let fn_name = Self::sanitize(&f.name);
                            let eq = self.eq_x(
                                r.ftypes[i].unwrap(),
                                &format!("a->{fn_name}"),
                                &format!("b->{fn_name}"),
                            );
                            let _ = writeln!(bo, "    if (!{eq}) return 0;");
                        }
                    }
                }
                bo.push_str("    return 1;\n");
            }
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = self.ast.enuminsts[ei].en;
                bo.push_str("    if (a->tag != b->tag) return 0;\n    switch (a->tag) {\n");
                for vi in 0..self.ast.enums[en].variants.len() {
                    let v = &self.ast.enums[en].variants[vi];
                    if !Self::empty_layout(&v.fields) {
                        let un = format!("u.v_{}", Self::sanitize(&v.name));
                        let tagk = self.tag_const(ei, vi);
                        let vt = self.variant_type(t, vi);
                        let eq = self.eq_x(vt, &format!("a->{un}"), &format!("b->{un}"));
                        let _ = writeln!(bo, "    case {tagk}: return {eq};");
                    }
                }
                bo.push_str("    default: return 1;\n    }\n");
            }
            TypeKind::Array { akind, sub, .. } => {
                let sub = *sub;
                if *akind == ArrayKind::Fixed {
                    let sz = self.arr_size(t);
                    let eq = self.eq_x(sub, "a->e[i]", "b->e[i]");
                    let _ = writeln!(
                        bo,
                        "    for (int64_t i = 0; i < {sz}; i++)\n        if (!{eq}) return 0;\n    return 1;"
                    );
                } else if self.bitwise_eq(sub) && self.arr_size(t) > 0 {
                    let (esz, bytes) = (
                        self.fixed_size(sub),
                        self.arr_size(t) * self.fixed_size(sub),
                    );
                    bo.push_str("    if (a->len != b->len) return 0;\n");
                    if bytes <= 64 && Self::int_size(self.len_store(t)) + bytes >= 8 {
                        let _ = writeln!(
                            bo,
                            "    int64_t n = (int64_t)a->len * {esz};\n    const uint8_t *pa = (const uint8_t *)a->e, *pb = (const uint8_t *)b->e;\n    uint64_t d = 0;"
                        );
                        let mut w = 0i64;
                        while w < bytes {
                            let cur = if w + 8 <= bytes { w } else { bytes - 8 };
                            let (at, ma) = if cur != 0 {
                                (format!(" + {cur}"), format!(" - {cur}"))
                            } else {
                                ("".into(), "".into())
                            };
                            let _ = writeln!(
                                bo,
                                "    d |= (gs_ld64(pa{at}) ^ gs_ld64(pb{at})) & gs_bytemask(n{ma});"
                            );
                            if w + 8 > bytes {
                                break;
                            }
                            w += 8;
                        }
                        bo.push_str("    return d == 0;\n");
                    } else {
                        let _ = writeln!(
                            bo,
                            "    return gs_memeq(a->e, b->e, (size_t)a->len * {esz});"
                        );
                    }
                } else {
                    let eq = self.eq_x(sub, "a->e[i]", "b->e[i]");
                    let _ = writeln!(
                        bo,
                        "    if (a->len != b->len) return 0;\n    for (int64_t i = 0; i < (int64_t)a->len; i++)\n        if (!{eq}) return 0;\n    return 1;"
                    );
                }
            }
            _ => unreachable!(),
        }
    }

    pub fn emit_eq_bytes(&mut self, bo: &mut String, t: TypeId) {
        fn rec(cg: &CodeGen<'_>, x: TypeId) -> bool {
            if cg.is_fix(x) {
                return cg.bitwise_eq(x);
            }
            match &cg.ast.types[x].kind {
                TypeKind::PrimInt(_) | TypeKind::Ref { .. } => true,
                TypeKind::Array { akind, sub, .. } => *akind != ArrayKind::Limited && rec(cg, *sub),
                TypeKind::Struct { .. } | TypeKind::Variant { .. } | TypeKind::Enum { .. } => {
                    cg.field_runs(x).into_iter().all(|run| {
                        run.fields
                            .iter()
                            .enumerate()
                            .all(|(i, f)| !f.is_pad && rec(cg, run.ftypes[i].unwrap()))
                    })
                }
                _ => false,
            }
        }
        if rec(self, t) {
            let (na, nb) = (self.size_x(t, "a"), self.size_x(t, "b"));
            let _ = writeln!(
                bo,
                "    int64_t na = {na}, nb = {nb}; return na == nb && memcmp(a, b, (size_t)na) == 0;"
            );
            return;
        }
        bo.push_str("    const uint8_t *pa = a, *pb = b;\n");
        self.emit_eq_walk(bo, t, "pa", "pb", 1);
        bo.push_str("    return 1;\n");
    }

    pub fn emit_eq_walk(&mut self, bo: &mut String, t: TypeId, pa: &str, pb: &str, depth: i32) {
        if self.is_fix(t) {
            let fsz = self.fixed_size(t);
            if self.bitwise_eq(t) {
                self.ct(t, true);
                let _ = writeln!(bo, "    if (memcmp({pa}, {pb}, {fsz}) != 0) return 0;");
            } else {
                let cty = self.ct(t, true);
                let eq = self.eq_x(
                    t,
                    &format!("(*({cty} *){pa})"),
                    &format!("(*({cty} *){pb})"),
                );
                let _ = writeln!(bo, "    if (!{eq}) return 0;");
            }
            let _ = writeln!(bo, "    {pa} += {fsz}; {pb} += {fsz};");
            return;
        }
        let kind = self.ast.types[t].kind.clone();
        match kind {
            TypeKind::PrimInt(IntStorage::Varint)
            | TypeKind::Ref {
                len_storage: Some(IntStorage::Varint),
                ..
            } => {
                let _ = writeln!(
                    bo,
                    "    {{ int64_t n = gs_uleb_size({pa}); if (gs_uleb_size({pb}) != n || memcmp({pa}, {pb}, (size_t)n) != 0) return 0; {pa} += n; {pb} += n; }}"
                );
            }
            TypeKind::Array { akind, sub, .. } => {
                let (la, lb, iv) = (
                    format!("na{depth}"),
                    format!("nb{depth}"),
                    format!("i{depth}"),
                );
                bo.push_str("    {\n");
                for (p, out) in [(pa, &la), (pb, &lb)] {
                    match akind {
                        ArrayKind::Var => {
                            let ls = self.len_store(t);
                            if ls == IntStorage::Varint {
                                let _ = writeln!(
                                    bo,
                                    "    int64_t {out} = GS_ULEB_READ({p}); {p} += GS_ULEB_SIZE({p});"
                                );
                            } else {
                                let _ = writeln!(
                                    bo,
                                    "    int64_t {out} = (int64_t)*({} *){p}; {p} += {};",
                                    Self::int_ct(ls, true),
                                    Self::int_size(ls)
                                );
                            }
                        }
                        ArrayKind::Limited => {
                            let _ = writeln!(
                                bo,
                                "    int64_t {out}cap = (int64_t)*(gs_u32 *){p}; int64_t {out} = (int64_t)*(gs_u32 *)({p} + 4); {p} += 8;"
                            );
                        }
                        _ => {
                            let _ = writeln!(bo, "    int64_t {out} = *(gs_i64 *){p}; {p} += 8;");
                        }
                    }
                }
                let _ = writeln!(
                    bo,
                    "    if ({la} != {lb}) return 0;\n    for (int64_t {iv} = 0; {iv} < {la}; {iv}++) {{"
                );
                self.emit_eq_walk(bo, sub, pa, pb, depth + 1);
                bo.push_str("    }\n");
                if akind == ArrayKind::Limited {
                    let fsz = self.fixed_size(sub);
                    let _ = writeln!(
                        bo,
                        "    {pa} += ({la}cap - {la}) * {fsz}; {pb} += ({lb}cap - {lb}) * {fsz};"
                    );
                }
                bo.push_str("    }\n");
            }
            TypeKind::Struct { .. } | TypeKind::Variant { .. } => {
                for r in self.field_runs(t) {
                    for (i, f) in r.fields.iter().enumerate() {
                        if !f.is_pad {
                            self.emit_eq_walk(bo, r.ftypes[i].unwrap(), pa, pb, depth);
                        } else if f.pad_size > 0 {
                            let _ =
                                writeln!(bo, "    {pa} += {}; {pb} += {};", f.pad_size, f.pad_size);
                        }
                    }
                }
            }
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = self.ast.enuminsts[ei].en;
                let (ts, tt) = (self.tag_size(en), Self::int_ct(self.tag_store(en), true));
                let _ = writeln!(
                    bo,
                    "    if (*({tt} *){pa} != *({tt} *){pb}) return 0;\n    switch (*({tt} *){pa}) {{"
                );
                for vi in 0..self.ast.enums[en].variants.len() {
                    let _ = writeln!(bo, "    case {vi}: {{\n        {pa} += {ts}; {pb} += {ts};");
                    let vt = self.variant_type(t, vi);
                    self.emit_eq_walk(bo, vt, pa, pb, depth + 1);
                    bo.push_str("    } break;\n");
                }
                bo.push_str("    }\n");
            }
            _ => unreachable!(),
        }
    }
}
