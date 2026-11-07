use crate::diag::Line;
pub use crate::token::{ArrayKind, IntStorage, TType};

pub type TypeId = usize;
pub type NodeId = usize;
pub type FnId = usize;
pub type StructId = usize;
pub type EnumId = usize;
pub type AliasId = usize;
pub type EffectId = usize;
pub type HandlerId = usize;
pub type VarDefId = usize;
pub type StructInstId = usize;
pub type EnumInstId = usize;
pub type FnSpecId = usize;

#[derive(Debug, Clone)]
pub struct EffectRef {
    pub name: String,
    pub ns: String,
    pub args: Vec<TypeId>,
    pub line: Line,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeIndex {
    pub name: String,
    pub ns: String,
    pub arr: Option<VarDefId>,
    pub upto: bool,
    /// Where the array's name begins.
    pub at: Line,
}

#[derive(Debug, Clone)]
pub enum TypeKind {
    Unresolved {
        name: String,
        ns: String,
        args: Vec<TypeId>,
        varmode: bool,
        expansion_binding: usize,
        expansion_error: String,
    },
    Generic {
        name: String,
        ns: String,
        args: Vec<TypeId>,
        varmode: bool,
        expansion_binding: usize,
        expansion_error: String,
        opaque: bool,
    },
    Struct {
        st: StructId,
        args: Vec<TypeId>,
        inst: Option<StructInstId>,
    },
    Enum {
        en: EnumId,
        args: Vec<TypeId>,
        varmode: bool,
        inst: Option<EnumInstId>,
    },
    PrimInt(IntStorage),
    PrimFloat {
        is_f32: bool,
    },
    PrimBool,
    Void,
    Array {
        akind: ArrayKind,
        sub: TypeId,
        size_expr: Option<NodeId>,
        len_storage: Option<IntStorage>,
        size: i64,
    },
    Slice {
        sub: TypeId,
    },
    Ref {
        sub: TypeId,
        optional: bool,
        len_storage: Option<IntStorage>,
        pool_name: String,
        pool_ns: String,
        pool: Option<VarDefId>,
    },
    Variant {
        adt: TypeId,
        name: String,
        variant: Option<usize>,
    },
    Fn {
        has_sig: bool,
        args: Vec<TypeId>,
        rets: Vec<TypeId>,
    },
    Refined {
        base: TypeId,
        pred: NodeId,
    },
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub cq: bool,
    /// A reference declared `excl` (language §9.6).
    pub excl: bool,
    pub alias_use: bool,
    pub tracked: bool,
    pub ix: Option<TypeIndex>,
    pub effects: Vec<EffectRef>,
    pub line: Line,
    pub detail_id: usize,
    pub twin: Option<TypeId>,
}

pub fn int_storage_name(s: IntStorage) -> &'static str {
    s.name()
}

pub fn flt_storage_name(is_f32: bool) -> &'static str {
    if is_f32 { "f32" } else { "f64" }
}

pub fn is_unsigned(s: IntStorage) -> bool {
    s.is_unsigned()
}

pub fn int_bits(s: IntStorage) -> u32 {
    match s {
        IntStorage::I8 | IntStorage::U8 => 8,
        IntStorage::I16 | IntStorage::U16 => 16,
        IntStorage::I32 | IntStorage::U32 => 32,
        _ => 64,
    }
}

pub fn int_range(s: IntStorage) -> (i64, i64) {
    match s {
        IntStorage::I8 => (-128, 127),
        IntStorage::I16 => (-32768, 32767),
        IntStorage::I32 => (i32::MIN as i64, i32::MAX as i64),
        IntStorage::U8 => (0, 255),
        IntStorage::U16 => (0, 65535),
        IntStorage::U32 => (0, u32::MAX as i64),
        IntStorage::U64 => (0, i64::MAX),
        _ => (i64::MIN, i64::MAX),
    }
}

pub fn fits_int_storage(v: i64, uns: bool, s: IntStorage) -> bool {
    if uns {
        return s == IntStorage::U64;
    }
    let (lo, hi) = int_range(s);
    v >= lo && v <= hi
}

pub fn wrap_storage(v: i64, s: IntStorage) -> i64 {
    match s {
        IntStorage::I8 => (v as i8) as i64,
        IntStorage::U8 => (v as u8) as i64,
        IntStorage::I16 => (v as i16) as i64,
        IntStorage::U16 => (v as u16) as i64,
        IntStorage::I32 => (v as i32) as i64,
        IntStorage::U32 => (v as u32) as i64,
        _ => v,
    }
}

pub fn add_ov(a: i64, b: i64, r: &mut i64) -> bool {
    let (res, ov) = a.overflowing_add(b);
    *r = res;
    ov
}

pub fn sub_ov(a: i64, b: i64, r: &mut i64) -> bool {
    let (res, ov) = a.overflowing_sub(b);
    *r = res;
    ov
}

pub fn mul_ov(a: i64, b: i64, r: &mut i64) -> bool {
    let (res, ov) = a.overflowing_mul(b);
    *r = res;
    ov
}

pub fn euclid_mod(a: i64, b: i64) -> i64 {
    if b == -1 {
        return 0;
    }
    let r = a % b;
    if r < 0 {
        let b_abs = if b < 0 {
            0u64.wrapping_sub(b as u64)
        } else {
            b as u64
        };
        (r as u64).wrapping_add(b_abs) as i64
    } else {
        r
    }
}

pub fn fold_int_op(op: TType, la: i64, rb: i64, s: IntStorage, out: &mut i64) -> bool {
    let bits = int_bits(s);
    if is_unsigned(s) {
        let a = la as u64;
        let b = rb as u64;
        let max = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        let r = match op {
            TType::Plus => a.wrapping_add(b),
            TType::Minus => a.wrapping_sub(b),
            TType::Mul => a.wrapping_mul(b),
            TType::Div => {
                if b == 0 {
                    return false;
                }
                a / b
            }
            TType::Mod => {
                if b == 0 {
                    return false;
                }
                a % b
            }
            TType::BitAnd => a & b,
            TType::BitOr => a | b,
            TType::Xor => a ^ b,
            TType::Shl => a << (b & ((bits as u64) - 1)),
            TType::Shr => (a & max) >> (b & ((bits as u64) - 1)),
            _ => return false,
        };
        *out = wrap_storage(r as i64, s);
        return true;
    }

    let a = la;
    let b = rb;
    let mut r = 0;
    match op {
        TType::Plus => {
            if add_ov(a, b, &mut r) {
                return false;
            }
        }
        TType::Minus => {
            if sub_ov(a, b, &mut r) {
                return false;
            }
        }
        TType::Mul => {
            if mul_ov(a, b, &mut r) {
                return false;
            }
        }
        TType::Div => {
            if b == 0 || (a == i64::MIN && b == -1) {
                return false;
            }
            r = a / b;
        }
        TType::Mod => {
            if b == 0 {
                return false;
            }
            r = euclid_mod(a, b);
        }
        TType::BitAnd => r = a & b,
        TType::BitOr => r = a | b,
        TType::Xor => r = a ^ b,
        TType::Shl => {
            let shifted = (a as u64) << (b & ((bits as i64) - 1));
            *out = wrap_storage(shifted as i64, s);
            return true;
        }
        TType::Shr => r = a >> (b & ((bits as i64) - 1)),
        _ => return false,
    }
    if !fits_int_storage(r, false, s) {
        return false;
    }
    *out = r;
    true
}

pub fn is_ref_or_slice(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::Ref { .. } | TypeKind::Slice { .. })
}

pub fn is_optional(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::Ref { optional: true, .. })
}

pub fn is_opaque(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::Generic { opaque: true, .. })
}

pub fn is_plain_ref(t: &TypeExpr) -> bool {
    matches!(
        t.kind,
        TypeKind::Ref {
            optional: false,
            len_storage: None,
            ..
        }
    )
}

pub fn is_rel_ref(t: &TypeExpr) -> bool {
    matches!(
        t.kind,
        TypeKind::Ref {
            len_storage: Some(_),
            ..
        }
    )
}

pub fn is_self_rel_ref(t: &TypeExpr) -> bool {
    matches!(
        t.kind,
        TypeKind::Ref {
            len_storage: Some(_),
            pool: None,
            ..
        }
    )
}

pub fn is_array_kind(t: &TypeExpr, k: ArrayKind) -> bool {
    matches!(t.kind, TypeKind::Array { akind, .. } if akind == k)
}

pub fn carries_pool(types: &[TypeExpr], t: &TypeExpr) -> bool {
    if let TypeKind::Ref {
        sub,
        optional: false,
        len_storage: None,
        ..
    } = t.kind
    {
        is_array_kind(&types[sub], ArrayKind::Grow)
    } else {
        false
    }
}

pub fn is_int_t(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::PrimInt(s) if s != IntStorage::Varint)
}

pub fn is_varint_t(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::PrimInt(IntStorage::Varint))
}

pub fn is_u8(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::PrimInt(IntStorage::U8)) && t.ix.is_none()
}

pub fn is_index_t(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::PrimInt(_)) && t.ix.is_some()
}

pub fn is_f32(t: &TypeExpr) -> bool {
    matches!(t.kind, TypeKind::PrimFloat { is_f32: true })
}

impl TypeExpr {
    pub fn is_ref_or_slice(&self) -> bool {
        is_ref_or_slice(self)
    }

    pub fn is_optional(&self) -> bool {
        is_optional(self)
    }

    pub fn is_opaque(&self) -> bool {
        is_opaque(self)
    }

    pub fn is_plain_ref(&self) -> bool {
        is_plain_ref(self)
    }

    pub fn is_rel_ref(&self) -> bool {
        is_rel_ref(self)
    }

    pub fn is_self_rel_ref(&self) -> bool {
        is_self_rel_ref(self)
    }

    pub fn is_array_kind(&self, k: ArrayKind) -> bool {
        is_array_kind(self, k)
    }

    pub fn carries_pool(&self, types: &[TypeExpr]) -> bool {
        carries_pool(types, self)
    }

    pub fn is_int_t(&self) -> bool {
        is_int_t(self)
    }

    pub fn is_varint_t(&self) -> bool {
        is_varint_t(self)
    }

    pub fn is_u8(&self) -> bool {
        is_u8(self)
    }

    pub fn is_index_t(&self) -> bool {
        is_index_t(self)
    }

    pub fn is_f32(&self) -> bool {
        is_f32(self)
    }

    pub fn ref_sub(&self) -> Option<TypeId> {
        match self.kind {
            TypeKind::Ref { sub, .. } => Some(sub),
            _ => None,
        }
    }

    pub fn slice_sub(&self) -> Option<TypeId> {
        match self.kind {
            TypeKind::Slice { sub } => Some(sub),
            _ => None,
        }
    }

    pub fn array_sub(&self) -> Option<TypeId> {
        match self.kind {
            TypeKind::Array { sub, .. } => Some(sub),
            _ => None,
        }
    }

    pub fn sub(&self) -> Option<TypeId> {
        match self.kind {
            TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } | TypeKind::Array { sub, .. } => {
                Some(sub)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SizeClass {
    #[default]
    Fixed,
    Variable,
    Resizable,
    Root,
}

#[derive(Debug, Clone)]
pub struct StructInst {
    pub st: StructId,
    pub args: Vec<TypeId>,
    pub ftypes: Vec<Option<TypeId>>,
    pub sclass: SizeClass,
    pub flat: bool,
    pub validated: bool,
    pub failed: bool,
    pub frame_obj: bool,
}

impl StructInst {
    pub fn new(st: StructId, args: Vec<TypeId>) -> Self {
        Self {
            st,
            args,
            ftypes: Vec::new(),
            sclass: SizeClass::Fixed,
            flat: true,
            validated: false,
            failed: false,
            frame_obj: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnumInst {
    pub en: EnumId,
    pub args: Vec<TypeId>,
    pub vftypes: Vec<Vec<Option<TypeId>>>,
    pub all_fixed: bool,
    pub self_rel: bool,
    pub var_class: SizeClass,
    pub flat: bool,
    pub validated: bool,
    pub failed: bool,
    pub vbuilt: Vec<u8>,
}

impl EnumInst {
    pub fn new(en: EnumId, args: Vec<TypeId>, _varmode: bool) -> Self {
        Self {
            en,
            args,
            vftypes: Vec::new(),
            all_fixed: true,
            self_rel: false,
            var_class: SizeClass::Variable,
            flat: true,
            validated: false,
            failed: false,
            vbuilt: Vec::new(),
        }
    }
}
