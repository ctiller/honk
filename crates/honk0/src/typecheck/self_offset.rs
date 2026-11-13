//! The byte offset `self` stores in a self-relative field (language §3.9):
//! the negation of the field's offset within the value under construction,
//! which the field's width must hold. Offsets follow the C representation's
//! layout (§13): fields in order, each its fixed size, pads as declared.

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

fn int_bytes(s: IntStorage) -> i64 {
    (int_bits(s) / 8) as i64
}

impl<'a> TypeCheck<'a> {
    /// The size of `t` when it is fixed, as §13 lays it out; None otherwise.
    fn fixed_bytes(&mut self, t: TypeId) -> Option<i64> {
        match self.ast.types[t].kind.clone() {
            TypeKind::PrimInt(IntStorage::Varint) => None,
            TypeKind::PrimInt(s) => Some(int_bytes(s)),
            TypeKind::PrimFloat { is_f32 } => Some(if is_f32 { 4 } else { 8 }),
            TypeKind::PrimBool => Some(1),
            TypeKind::Ref {
                len_storage: Some(IntStorage::Varint),
                ..
            } => None,
            TypeKind::Ref {
                len_storage: Some(s),
                ..
            } => Some(int_bytes(s)),
            TypeKind::Ref { sub, .. } => Some(if self.class_of(sub) == SizeClass::Resizable {
                16
            } else {
                8
            }),
            TypeKind::Slice { .. } => Some(16),
            TypeKind::Struct { .. } => {
                let si = self.get_struct_inst(t);
                let st = self.ast.structinsts[si].st;
                let fields = self.ast.structs[st].fields.clone();
                let ftypes = self.ast.structinsts[si].ftypes.clone();
                self.field_offset(&fields, &ftypes, fields.len())
                    .map(|sz| sz.max(1))
            }
            TypeKind::Enum { .. } => {
                let ei = self.get_enum_inst(t);
                let en = self.ast.enuminsts[ei].en;
                let n = self.ast.enums[en].variants.len();
                let mut most = 0;
                for vi in 0..n {
                    let fields = self.ast.enums[en].variants[vi].fields.clone();
                    let ftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
                    most = most.max(self.field_offset(&fields, &ftypes, fields.len())?);
                }
                Some(if n <= 256 { 1 } else { 2 } + most)
            }
            TypeKind::Array {
                akind: akind @ (ArrayKind::Fixed | ArrayKind::Limited),
                sub,
                ..
            } => {
                let n = self.array_size(t);
                let each = self.fixed_bytes(sub)?;
                let len = match (akind, n) {
                    (ArrayKind::Fixed, _) => 0,
                    (_, k) if k < 0 => return None,
                    (_, k) if k <= 255 => 1,
                    (_, k) if k <= 65535 => 2,
                    (_, k) if k <= u32::MAX as i64 => 4,
                    _ => 8,
                };
                n.checked_mul(each)?.checked_add(len)
            }
            _ => None,
        }
    }

    /// What a pad before a field of type `t` aligns to (§13).
    fn pad_align_of(&self, t: TypeId) -> i64 {
        match self.ast.types[t].kind {
            TypeKind::PrimInt(IntStorage::Varint)
            | TypeKind::Ref {
                len_storage: Some(IntStorage::Varint),
                ..
            } => 1,
            TypeKind::PrimInt(s)
            | TypeKind::Ref {
                len_storage: Some(s),
                ..
            } => int_bytes(s),
            TypeKind::PrimFloat { is_f32 } => {
                if is_f32 {
                    4
                } else {
                    8
                }
            }
            TypeKind::Ref { .. } | TypeKind::Slice { .. } => 8,
            _ => 1,
        }
    }

    /// The offset of field `upto` of `fields` (their size when it is past
    /// the last), or None when a field before it is not fixed.
    fn field_offset(
        &mut self,
        fields: &[Field],
        ftypes: &[Option<TypeId>],
        upto: usize,
    ) -> Option<i64> {
        let mut off = 0i64;
        for (i, f) in fields.iter().enumerate().take(upto) {
            if !f.is_pad {
                off = off.checked_add(self.fixed_bytes(ftypes[i]?)?)?;
            } else if f.pad_size >= 0 {
                off += f.pad_size;
            } else {
                let next = (i + 1..fields.len()).find(|&j| !fields[j].is_pad);
                let a = next
                    .and_then(|j| ftypes[j])
                    .map_or(1, |t| self.pad_align_of(t));
                off = (off + a - 1) / a * a;
            }
        }
        Some(off)
    }

    /// `self` (node `n`) in field `fidx` of a literal of `fields` built as
    /// a `selft`: the field's width holds the negation of its offset, which
    /// in an ADT value counts the tag before the payload (§3.9, §13.2).
    pub fn check_self_offset(
        &mut self,
        n: NodeId,
        (ft, selft): (TypeId, TypeId),
        fields: &[Field],
        ftypes: &[TypeId],
        fidx: usize,
    ) {
        let TypeKind::Ref {
            len_storage: Some(w),
            pool: None,
            ..
        } = self.ast.types[ft].kind
        else {
            return;
        };
        let bits = int_bits(w);
        if w == IntStorage::Varint || bits >= 64 {
            return;
        }
        let ftypes: Vec<Option<TypeId>> = ftypes.iter().map(|&t| Some(t)).collect();
        let tag = match self.ast.types[selft].kind {
            TypeKind::Enum { en, .. } => {
                if self.ast.enums[en].variants.len() <= 256 {
                    1
                } else {
                    2
                }
            }
            _ => 0,
        };
        if let Some(off) = self.field_offset(fields, &ftypes, fidx)
            && off + tag > 1i64 << (bits - 1)
        {
            let wn = int_storage_name(w);
            let off = off + tag;
            self.error(n, format!("self at offset {off} does not fit {wn}"));
        }
    }
}
