use std::collections::HashSet;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

impl<'a> CodeGen<'a> {
    pub fn empty_layout(fields: &[Field]) -> bool {
        fields.iter().all(|f| f.is_pad && f.pad_size <= 0)
    }

    pub fn t_eq(&self, a: TypeId, b: TypeId) -> bool {
        if a == b {
            return true;
        }
        let (ta, tb) = (&self.ast.types[a], &self.ast.types[b]);
        match &ta.kind {
            TypeKind::PrimInt(x) => matches!(&tb.kind, TypeKind::PrimInt(y) if x == y),
            TypeKind::PrimFloat { is_f32: x } => {
                matches!(&tb.kind, TypeKind::PrimFloat { is_f32: y } if x == y)
            }
            TypeKind::PrimBool => matches!(&tb.kind, TypeKind::PrimBool),
            TypeKind::Void => matches!(&tb.kind, TypeKind::Void),
            TypeKind::Fn { .. } => matches!(&tb.kind, TypeKind::Fn { .. }),
            TypeKind::Struct { .. } => {
                matches!(&tb.kind, TypeKind::Struct { .. }) && self.si(a) == self.si(b)
            }
            TypeKind::Enum { varmode: x, .. } => {
                matches!(&tb.kind, TypeKind::Enum { varmode: y, .. } if x == y)
                    && self.ei_of(a) == self.ei_of(b)
            }
            TypeKind::Slice { sub: x } => {
                matches!(&tb.kind, TypeKind::Slice { sub: y } if self.t_eq(*x, *y))
            }
            TypeKind::Array { akind, sub, .. } => {
                let TypeKind::Array {
                    akind: bk, sub: bs, ..
                } = &tb.kind
                else {
                    return false;
                };
                if akind != bk || !self.t_eq(*sub, *bs) {
                    return false;
                }
                match akind {
                    ArrayKind::Fixed | ArrayKind::Limited => self.arr_size(a) == self.arr_size(b),
                    ArrayKind::Var => self.len_store(a) == self.len_store(b),
                    _ => true,
                }
            }
            TypeKind::Ref {
                optional,
                len_storage,
                sub,
                ..
            } => {
                let TypeKind::Ref {
                    optional: bo,
                    len_storage: bl,
                    sub: bs,
                    ..
                } = &tb.kind
                else {
                    return false;
                };
                optional == bo && len_storage == bl && self.t_eq(*sub, *bs)
            }
            TypeKind::Variant { adt, variant, name } => {
                let TypeKind::Variant {
                    adt: ba,
                    variant: bv,
                    name: bn,
                } = &tb.kind
                else {
                    return false;
                };
                let sv = if variant.is_some() && bv.is_some() {
                    variant == bv
                } else {
                    name == bn
                };
                sv && self.t_eq(*adt, *ba)
            }
            _ => false,
        }
    }

    pub fn si(&self, t: TypeId) -> StructInstId {
        let TypeKind::Struct { st, args, inst } = &self.ast.types[t].kind else {
            unreachable!()
        };
        inst.unwrap_or_else(|| {
            self.ast.structs[*st]
                .insts
                .iter()
                .copied()
                .find(|&id| {
                    let s = &self.ast.structinsts[id];
                    s.args.len() == args.len()
                        && s.args.iter().zip(args).all(|(&a, &b)| self.t_eq(a, b))
                })
                .expect("struct instance not found")
        })
    }

    pub fn ei_of(&self, t: TypeId) -> EnumInstId {
        let TypeKind::Enum { en, args, inst, .. } = &self.ast.types[t].kind else {
            unreachable!()
        };
        inst.unwrap_or_else(|| {
            self.ast.enums[*en]
                .insts
                .iter()
                .copied()
                .find(|&id| {
                    let e = &self.ast.enuminsts[id];
                    e.args.len() == args.len()
                        && e.args.iter().zip(args).all(|(&a, &b)| self.t_eq(a, b))
                })
                .expect("enum instance not found")
        })
    }

    pub fn ei_var(&self, t: TypeId) -> EnumInstId {
        match self.ast.types[t].kind {
            TypeKind::Variant { adt, .. } => self.ei_of(adt),
            _ => unreachable!("not a variant type"),
        }
    }

    pub fn field_runs(&self, t: TypeId) -> Vec<CgFieldRun> {
        let ast = &self.ast;
        match &ast.types[t].kind {
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                vec![CgFieldRun {
                    key: LayoutKey::Struct(si),
                    fields: ast.structs[ast.structinsts[si].st].fields.clone(),
                    ftypes: ast.structinsts[si].ftypes.clone(),
                }]
            }
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = ast.enuminsts[ei].en;
                (0..ast.enums[en].variants.len())
                    .map(|vi| CgFieldRun {
                        key: LayoutKey::Variant(ei, vi),
                        fields: ast.enums[en].variants[vi].fields.clone(),
                        ftypes: ast.enuminsts[ei].vftypes[vi].clone(),
                    })
                    .collect()
            }
            TypeKind::Variant { variant, name, .. } => {
                let ei = self.ei_var(t);
                let en = ast.enuminsts[ei].en;
                let vi = variant.unwrap_or_else(|| {
                    ast.enums[en].find_variant(name).expect("variant not found")
                });
                vec![CgFieldRun {
                    key: LayoutKey::Variant(ei, vi),
                    fields: ast.enums[en].variants[vi].fields.clone(),
                    ftypes: ast.enuminsts[ei].vftypes[vi].clone(),
                }]
            }
            _ => Vec::new(),
        }
    }

    pub fn cls(&self, t: TypeId) -> SizeClass {
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(IntStorage::Varint)
            | TypeKind::Ref {
                len_storage: Some(IntStorage::Varint),
                ..
            }
            | TypeKind::Array {
                akind: ArrayKind::Var,
                ..
            } => SizeClass::Variable,
            TypeKind::Array {
                akind: ArrayKind::Limited,
                ..
            } if self.arr_size(t) < 0 => SizeClass::Variable,
            TypeKind::Array {
                akind: ArrayKind::Grow | ArrayKind::GrowShrink,
                ..
            } => SizeClass::Resizable,
            TypeKind::Struct { .. } => self.ast.structinsts[self.si(t)].sclass,
            TypeKind::Enum { varmode: true, .. } => self.ast.enuminsts[self.ei_of(t)].var_class,
            TypeKind::Variant { .. } => {
                let mut c = SizeClass::Fixed;
                self.each_field(t, |cg, ft| c = c.max(cg.cls(ft)));
                c
            }
            _ => SizeClass::Fixed,
        }
    }

    pub fn fo_tail_hdr(&self, t: TypeId, obj: &str) -> String {
        let si = self.si(t);
        let fields = &self.ast.structs[self.ast.structinsts[si].st].fields;
        let ti = fields
            .iter()
            .rposition(|f| !f.is_pad)
            .expect("no real field");
        let s = format!("{obj}.{}", Self::sanitize(&fields[ti].name));
        let ft = self.ast.structinsts[si].ftypes[ti].expect("ftype missing");
        if self.is_frame_obj(ft) {
            self.fo_tail_hdr(ft, &s)
        } else {
            s
        }
    }

    pub fn fo_tail_arr(&self, t: TypeId) -> TypeId {
        let si = self.si(t);
        let fields = &self.ast.structs[self.ast.structinsts[si].st].fields;
        let ti = fields
            .iter()
            .rposition(|f| !f.is_pad)
            .expect("no real field");
        let ft = self.ast.structinsts[si].ftypes[ti].expect("ftype missing");
        if self.is_frame_obj(ft) {
            self.fo_tail_arr(ft)
        } else {
            ft
        }
    }

    pub fn fo_prefix_size(&mut self, t: TypeId) -> String {
        format!("(sizeof({}) - sizeof(gs_rhdr))", self.ct(t, true))
    }

    pub fn fo_bytes_prefix(&self, t: TypeId) -> i64 {
        let si = self.si(t);
        let fields = &self.ast.structs[self.ast.structinsts[si].st].fields;
        let ftypes = &self.ast.structinsts[si].ftypes;
        let mut n = 0;
        for (i, f) in fields.iter().enumerate() {
            if f.is_pad {
                if f.pad_size > 0 {
                    n += f.pad_size;
                }
                continue;
            }
            let ft = ftypes[i].expect("ftype missing");
            if self.is_resz(ft) {
                return n + if self.is_frame_obj(ft) {
                    self.fo_bytes_prefix(ft)
                } else {
                    0
                };
            }
            n += self.fixed_size(ft);
        }
        unreachable!("a frame object ends in its tail");
    }

    pub fn is_fat_ref(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Ref {
                len_storage: None,
                sub,
                ..
            } => self.is_resz(*sub),
            _ => false,
        }
    }

    pub fn holds_fat_ref(&self, t: TypeId) -> bool {
        let mut open = HashSet::new();
        self.holds_fat_ref_in(t, &mut open)
    }

    pub fn holds_fat_ref_in(&self, t: TypeId, open: &mut HashSet<LayoutKey>) -> bool {
        if self.is_root(t) {
            return true;
        }
        match &self.ast.types[t].kind {
            TypeKind::Ref { sub, .. } => self.is_fat_ref(t) || self.holds_fat_ref_in(*sub, open),
            TypeKind::Slice { sub } | TypeKind::Array { sub, .. } => {
                self.holds_fat_ref_in(*sub, open)
            }
            _ => self.field_runs(t).into_iter().any(|r| {
                open.insert(r.key)
                    && r.ftypes
                        .into_iter()
                        .flatten()
                        .any(|ft| self.holds_fat_ref_in(ft, open))
            }),
        }
    }

    pub fn len_store(&self, t: TypeId) -> IntStorage {
        let TypeKind::Array {
            akind, len_storage, ..
        } = &self.ast.types[t].kind
        else {
            unreachable!("not an array")
        };
        match akind {
            ArrayKind::Var => len_storage.unwrap_or(IntStorage::U32),
            ArrayKind::Limited => match self.arr_size(t) {
                k if k < 0 => IntStorage::U32,
                k if k <= 255 => IntStorage::U8,
                k if k <= 65535 => IntStorage::U16,
                k if k <= u32::MAX as i64 => IntStorage::U32,
                _ => IntStorage::U64,
            },
            _ => unreachable!("invalid array kind for len_store"),
        }
    }

    pub fn int_ct(s: IntStorage, unaligned: bool) -> &'static str {
        if unaligned {
            match s {
                IntStorage::I8 => "int8_t",
                IntStorage::U8 => "uint8_t",
                IntStorage::I16 => "gs_i16",
                IntStorage::I32 => "gs_i32",
                IntStorage::U16 => "gs_u16",
                IntStorage::U32 => "gs_u32",
                IntStorage::U64 => "gs_u64",
                _ => "gs_i64",
            }
        } else {
            match s {
                IntStorage::I8 => "int8_t",
                IntStorage::U8 => "uint8_t",
                IntStorage::I16 => "int16_t",
                IntStorage::I32 => "int32_t",
                IntStorage::U16 => "uint16_t",
                IntStorage::U32 => "uint32_t",
                IntStorage::U64 => "uint64_t",
                _ => "int64_t",
            }
        }
    }

    pub fn int_sfx(s: IntStorage) -> &'static str {
        match s {
            IntStorage::I8 => "i8",
            IntStorage::I16 => "i16",
            IntStorage::I32 => "i32",
            IntStorage::U8 => "u8",
            IntStorage::U16 => "u16",
            IntStorage::U32 => "u32",
            IntStorage::U64 => "u64",
            _ => "i64",
        }
    }

    pub fn rel_ct_storage(s: IntStorage, uns: bool) -> &'static str {
        match (Self::int_size(s), uns) {
            (1, true) => "uint8_t",
            (1, false) => "int8_t",
            (2, true) => "gs_u16",
            (2, false) => "gs_i16",
            (4, true) => "gs_u32",
            (4, false) => "gs_i32",
            (_, true) => "gs_u64",
            (_, false) => "gs_i64",
        }
    }

    pub fn rel_ct(&self, rt: TypeId) -> &'static str {
        match &self.ast.types[rt].kind {
            TypeKind::Ref {
                len_storage: Some(s),
                pool,
                ..
            } => Self::rel_ct_storage(*s, pool.is_some()),
            _ => unreachable!("not a relative ref"),
        }
    }

    pub fn pad_align(&self, t: TypeId) -> i64 {
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(s)
            | TypeKind::Ref {
                len_storage: Some(s),
                ..
            } => {
                if *s == IntStorage::Varint {
                    1
                } else {
                    Self::int_size(*s)
                }
            }
            TypeKind::PrimFloat { is_f32 } => {
                if *is_f32 {
                    4
                } else {
                    8
                }
            }
            TypeKind::Ref {
                len_storage: None, ..
            }
            | TypeKind::Slice { .. } => 8,
            _ => 1,
        }
    }

    pub fn layout_fields(&self, fields: &[Field], ftypes: &[Option<TypeId>]) -> Layout {
        let mut lo = Layout::default();
        let mut off = 0i64;
        for (i, f) in fields.iter().enumerate() {
            lo.offs.push(off);
            if f.is_pad {
                if f.pad_size >= 0 {
                    off += f.pad_size;
                } else {
                    let nt = (i + 1..fields.len())
                        .find(|&j| !fields[j].is_pad)
                        .and_then(|j| ftypes[j]);
                    let a = nt.map_or(1, |t| self.pad_align(t));
                    off = (off + a - 1) / a * a;
                }
            } else {
                off += self.fixed_size(ftypes[i].expect("ftype missing"));
            }
        }
        lo.size = off;
        lo
    }

    pub fn struct_layout(&self, si: StructInstId) -> Layout {
        if let Some(lo) = self.layouts.get(&LayoutKey::Struct(si)) {
            return lo.clone();
        }
        let st = self.ast.structinsts[si].st;
        self.layout_fields(
            &self.ast.structs[st].fields,
            &self.ast.structinsts[si].ftypes,
        )
    }

    pub fn variant_layout(&self, ei: EnumInstId, vi: usize) -> Layout {
        if let Some(lo) = self.layouts.get(&LayoutKey::Variant(ei, vi)) {
            return lo.clone();
        }
        let en = self.ast.enuminsts[ei].en;
        self.layout_fields(
            &self.ast.enums[en].variants[vi].fields,
            &self.ast.enuminsts[ei].vftypes[vi],
        )
    }

    pub fn fixed_size(&self, t: TypeId) -> i64 {
        let ast = &self.ast;
        match &ast.types[t].kind {
            TypeKind::PrimInt(s) => Self::int_size(*s),
            TypeKind::PrimFloat { is_f32 } => {
                if *is_f32 {
                    4
                } else {
                    8
                }
            }
            TypeKind::PrimBool => 1,
            TypeKind::Ref {
                len_storage: Some(s),
                ..
            } => Self::int_size(*s),
            TypeKind::Ref {
                len_storage: None,
                sub,
                ..
            } => {
                if self.is_resz(*sub) {
                    16
                } else {
                    8
                }
            }
            TypeKind::Slice { .. } => 16,
            TypeKind::Struct { .. } => match self.struct_layout(self.si(t)).size {
                0 => 1,
                sz => sz,
            },
            TypeKind::Enum { .. } => {
                let ei = self.ei_of(t);
                let en = ast.enuminsts[ei].en;
                let maxp = (0..ast.enums[en].variants.len())
                    .map(|vi| self.variant_layout(ei, vi).size)
                    .max()
                    .unwrap_or(0);
                self.tag_size(en) + maxp
            }
            TypeKind::Variant { variant, name, .. } => {
                let ei = self.ei_var(t);
                let en = ast.enuminsts[ei].en;
                let vi = variant.unwrap_or_else(|| {
                    ast.enums[en].find_variant(name).expect("variant not found")
                });
                self.variant_layout(ei, vi).size
            }
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                sub,
                ..
            } => self.arr_size(t) * self.fixed_size(*sub),
            TypeKind::Array {
                akind: ArrayKind::Limited,
                sub,
                ..
            } => Self::int_size(self.len_store(t)) + self.arr_size(t) * self.fixed_size(*sub),
            _ => 0,
        }
    }

    pub fn sanitize(name: &str) -> String {
        let mut s = if name.is_empty() {
            "_".to_string()
        } else {
            name.replace('#', "_")
        };
        s.push_str("_g");
        s
    }

    pub fn sanitize_ns(ns: &str, name: &str) -> String {
        if ns.is_empty() {
            Self::sanitize(name)
        } else {
            format!("{ns}_{name}_g{}", ns.len())
        }
    }

    pub fn unique(&mut self, base: impl Into<String>) -> String {
        let base = base.into();
        (1..)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}_{n}")
                }
            })
            .find(|s| self.used.insert(s.clone()))
            .unwrap()
    }

    pub fn mangle(&mut self, t: TypeId) -> String {
        let raw = self.raw_mangle(t);
        if let Some(owners) = self.mangleowners.get(&raw) {
            for (o, m) in owners {
                if self.same_mangle(*o, t) {
                    return m.clone();
                }
            }
        }
        let m = (1..)
            .map(|n| {
                if n == 1 {
                    raw.clone()
                } else {
                    format!("{raw}_m{}", n - 1)
                }
            })
            .find(|c| !self.mangles.contains(c))
            .unwrap();
        self.mangles.insert(m.clone());
        self.mangleowners
            .entry(raw)
            .or_default()
            .push((t, m.clone()));
        m
    }

    pub fn same_mangle(&self, a: TypeId, b: TypeId) -> bool {
        if a == b {
            return true;
        }
        let (ta, tb) = (&self.ast.types[a], &self.ast.types[b]);
        let same_args = |x: &[TypeId], y: &[TypeId]| {
            x.len() == y.len() && x.iter().zip(y).all(|(&i, &j)| self.same_mangle(i, j))
        };
        match &ta.kind {
            TypeKind::PrimInt(x) => match &tb.kind {
                TypeKind::PrimInt(y) => {
                    x == y
                        && ta.ix.as_ref().map(|i| (&i.arr, i.upto))
                            == tb.ix.as_ref().map(|i| (&i.arr, i.upto))
                }
                _ => false,
            },
            TypeKind::Struct { st, args, .. } => match &tb.kind {
                TypeKind::Struct {
                    st: bs, args: ba, ..
                } => st == bs && same_args(args, ba),
                _ => false,
            },
            TypeKind::Enum {
                en, args, varmode, ..
            } => match &tb.kind {
                TypeKind::Enum {
                    en: be,
                    args: ba,
                    varmode: bv,
                    ..
                } => en == be && varmode == bv && same_args(args, ba),
                _ => false,
            },
            TypeKind::Variant { adt, variant, name } => match &tb.kind {
                TypeKind::Variant {
                    adt: ba,
                    variant: bv,
                    name: bn,
                } => {
                    let sv = if variant.is_some() && bv.is_some() {
                        variant == bv
                    } else {
                        name == bn
                    };
                    sv && self.same_mangle(*adt, *ba)
                }
                _ => false,
            },
            TypeKind::Slice { sub } => {
                matches!(&tb.kind, TypeKind::Slice { sub: bs } if self.same_mangle(*sub, *bs))
            }
            TypeKind::Ref {
                optional,
                len_storage,
                sub,
                ..
            } => {
                let TypeKind::Ref {
                    optional: bo,
                    len_storage: bl,
                    sub: bs,
                    ..
                } = &tb.kind
                else {
                    return false;
                };
                optional == bo && len_storage == bl && self.same_mangle(*sub, *bs)
            }
            TypeKind::Array { akind, sub, .. } => {
                let TypeKind::Array {
                    akind: bk, sub: bs, ..
                } = &tb.kind
                else {
                    return false;
                };
                if akind != bk || !self.same_mangle(*sub, *bs) {
                    return false;
                }
                match akind {
                    ArrayKind::Fixed | ArrayKind::Limited => self.arr_size(a) == self.arr_size(b),
                    ArrayKind::Var => self.len_store(a) == self.len_store(b),
                    _ => true,
                }
            }
            _ => self.t_eq(a, b),
        }
    }

    pub fn raw_mangle(&mut self, t: TypeId) -> String {
        let kind = self.ast.types[t].kind.clone();
        let ix = self.ast.types[t].ix.clone();
        match kind {
            TypeKind::PrimInt(IntStorage::Varint) => "vi".to_string(),
            TypeKind::PrimInt(s) => match ix {
                Some(ix) => {
                    let next = self.ixmangles.len() as i32;
                    let idx = *self.ixmangles.entry(ix.arr.unwrap_or(0)).or_insert(next);
                    format!(
                        "{}{}{idx}",
                        Self::int_sfx(s),
                        if ix.upto { "b" } else { "x" }
                    )
                }
                None => Self::int_sfx(s).to_string(),
            },
            TypeKind::PrimFloat { is_f32 } => if is_f32 { "f32" } else { "f64" }.to_string(),
            TypeKind::PrimBool => "b".to_string(),
            TypeKind::Struct { st, args, .. } => {
                let mut s = Self::sanitize_ns(&self.ast.structs[st].ns, &self.ast.structs[st].name);
                for a in args {
                    s.push('_');
                    s.push_str(&self.mangle(a));
                }
                s
            }
            TypeKind::Enum {
                en, args, varmode, ..
            } => {
                let mut s = Self::sanitize_ns(&self.ast.enums[en].ns, &self.ast.enums[en].name);
                for a in args {
                    s.push('_');
                    s.push_str(&self.mangle(a));
                }
                if varmode {
                    s.push_str("_vm");
                }
                s
            }
            TypeKind::Variant { adt, name, .. } => {
                let m = self.mangle(adt);
                format!("{m}_{name}_p")
            }
            TypeKind::Array { akind, sub, .. } => {
                let m = self.mangle(sub);
                match akind {
                    ArrayKind::Fixed => format!("a{}_{m}", self.arr_size(t)),
                    ArrayKind::Var => format!("v{}_{m}", self.len_store(t).name()),
                    ArrayKind::Limited if self.arr_size(t) >= 0 => {
                        format!("l{}_{m}", self.arr_size(t))
                    }
                    ArrayKind::Limited => format!("lv_{m}"),
                    ArrayKind::Grow => format!("gw_{m}"),
                    _ => format!("gx_{m}"),
                }
            }
            TypeKind::Slice { sub } => format!("sl_{}", self.mangle(sub)),
            TypeKind::Ref {
                optional,
                len_storage,
                sub,
                ..
            } => {
                let p = if optional { "o" } else { "r" };
                let l = len_storage.map_or(String::new(), |s| format!("l{}", s.name()));
                format!("{p}{l}_{}", self.mangle(sub))
            }
            _ => "void".to_string(),
        }
    }
}
