use std::collections::HashSet;

use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

#[derive(Debug, Clone)]
pub struct FieldRun {
    pub fields: Vec<Field>,
    pub ftypes: Vec<Option<TypeId>>,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
enum ReachKey {
    Struct(StructInstId),
    Enum(EnumInstId),
    Variant(EnumInstId, usize),
}

impl<'a> TypeCheck<'a> {
    /// The field types of each run of `t` (its struct, each variant of its
    /// enum, or its variant), without the field declarations.
    pub fn field_type_runs(&mut self, t: TypeId) -> Vec<Vec<Option<TypeId>>> {
        match self.ast.types[t].kind {
            TypeKind::Struct { .. } => {
                let inst_id = self.get_struct_inst(t);
                vec![self.ast.structinsts[inst_id].ftypes.clone()]
            }
            TypeKind::Enum { .. } => {
                let inst_id = self.get_enum_inst(t);
                self.ast.enuminsts[inst_id].vftypes.clone()
            }
            TypeKind::Variant { adt, variant, .. } => {
                let inst_id = self.get_enum_inst(adt);
                vec![self.ast.enuminsts[inst_id].vftypes[variant.unwrap_or(0)].clone()]
            }
            _ => Vec::new(),
        }
    }

    pub fn field_runs(&mut self, t: TypeId) -> Vec<FieldRun> {
        match &self.ast.types[t].kind.clone() {
            TypeKind::Struct { st, .. } => {
                let st = *st;
                let inst_id = self.get_struct_inst(t);
                let (fields, ftypes) = (
                    self.ast.structs[st].fields.clone(),
                    self.ast.structinsts[inst_id].ftypes.clone(),
                );
                vec![FieldRun { fields, ftypes }]
            }
            TypeKind::Enum { en, .. } => {
                let en = *en;
                let inst_id = self.get_enum_inst(t);
                let (variants, vftypes) = (
                    self.ast.enums[en].variants.clone(),
                    self.ast.enuminsts[inst_id].vftypes.clone(),
                );
                variants
                    .into_iter()
                    .zip(vftypes)
                    .map(|(v, fts)| FieldRun {
                        fields: v.fields,
                        ftypes: fts,
                    })
                    .collect()
            }
            TypeKind::Variant { adt, variant, .. } => {
                let adt = *adt;
                let inst_id = self.get_enum_inst(adt);
                let en = self.ast.enuminsts[inst_id].en;
                let vi = variant.unwrap_or(0);
                let fields = self.ast.enums[en].variants[vi].fields.clone();
                let ftypes = self.ast.enuminsts[inst_id].vftypes[vi].clone();
                vec![FieldRun { fields, ftypes }]
            }
            _ => Vec::new(),
        }
    }

    pub fn any_field<F: FnMut(&mut Self, TypeId) -> bool>(&mut self, t: TypeId, mut f: F) -> bool {
        for run in self.field_type_runs(t) {
            for ft in run.into_iter().flatten() {
                if f(self, ft) {
                    return true;
                }
            }
        }
        false
    }

    pub fn each_field<F: FnMut(&mut Self, TypeId)>(&mut self, t: TypeId, mut f: F) {
        for run in self.field_type_runs(t) {
            for ft in run.into_iter().flatten() {
                f(self, ft);
            }
        }
    }

    pub fn class_of(&mut self, t: TypeId) -> SizeClass {
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(s) => {
                if *s == IntStorage::Varint {
                    SizeClass::Variable
                } else {
                    SizeClass::Fixed
                }
            }
            TypeKind::Ref { len_storage, .. } => {
                if *len_storage == Some(IntStorage::Varint) {
                    SizeClass::Variable
                } else {
                    SizeClass::Fixed
                }
            }
            TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::Slice { .. } => {
                SizeClass::Fixed
            }
            TypeKind::Struct { st, .. } => {
                let (st, inst_id) = (*st, self.get_struct_inst(t));
                if !self.ast.structinsts[inst_id].validated {
                    let (st_name, line) =
                        (self.ast.structs[st].name.clone(), self.ast.types[t].line);
                    self.error_line(line, format!("struct {st_name} contains itself by value"));
                }
                self.ast.structinsts[inst_id].sclass
            }
            TypeKind::Enum { en, varmode, .. } => {
                if !*varmode {
                    return SizeClass::Fixed;
                }
                let (en, inst_id) = (*en, self.get_enum_inst(t));
                if !self.ast.enuminsts[inst_id].validated {
                    let (en_name, line) = (self.ast.enums[en].name.clone(), self.ast.types[t].line);
                    self.error_line(line, format!("enum {en_name} contains itself by value"));
                }
                self.ast.enuminsts[inst_id].var_class
            }
            TypeKind::Array { akind, .. } => match akind {
                ArrayKind::Fixed => SizeClass::Fixed,
                ArrayKind::Var => SizeClass::Variable,
                ArrayKind::Limited => {
                    if self.array_size(t) >= 0 {
                        SizeClass::Fixed
                    } else {
                        SizeClass::Variable
                    }
                }
                _ => SizeClass::Resizable,
            },
            TypeKind::Variant { .. } => {
                let mut c = SizeClass::Fixed;
                for run in self.field_type_runs(t) {
                    for ft in run.into_iter().flatten() {
                        c = c.max(self.class_of(ft));
                    }
                }
                c
            }
            _ => SizeClass::Fixed,
        }
    }

    // Resizable array headers have fixed offsets; their elements live separately.
    // Ordinary resizable structs inherit variable layout only from their fields.
    pub fn variable_stored_layout(&mut self, t: TypeId) -> bool {
        self.variable_stored_layout_in(t, &mut HashSet::new())
    }

    fn variable_stored_layout_in(&mut self, t: TypeId, visiting: &mut HashSet<TypeId>) -> bool {
        match self.class_of(t) {
            SizeClass::Variable => return true,
            SizeClass::Resizable => {}
            _ => return false,
        }
        match self.ast.types[t].kind {
            TypeKind::Array { .. } => false,
            TypeKind::Struct { .. } => {
                // Valid by-value layouts are acyclic. Stay conservative if an
                // incomplete or malformed layout nevertheless reaches us.
                if !visiting.insert(t) {
                    return true;
                }
                let dependent = self
                    .field_type_runs(t)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|ft| self.variable_stored_layout_in(ft, visiting));
                visiting.remove(&t);
                dependent
            }
            // Resizable ADTs are stored on the data stack, not as frame objects.
            _ => true,
        }
    }

    pub fn is_flat(&mut self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Ref { .. } | TypeKind::Slice { .. } => false,
            TypeKind::Struct { .. } => {
                let i = self.get_struct_inst(t);
                self.ast.structinsts[i].flat
            }
            TypeKind::Enum { .. } => {
                let i = self.get_enum_inst(t);
                self.ast.enuminsts[i].flat
            }
            TypeKind::Array { sub, .. } => {
                let s = *sub;
                self.is_flat(s)
            }
            TypeKind::Variant { .. } => !self.any_field(t, |tc, ft| !tc.is_flat(ft)),
            _ => true,
        }
    }

    fn walk_reach(
        &mut self,
        t: TypeId,
        pred: &dyn Fn(&mut Self, TypeId) -> bool,
        seen: &mut HashSet<ReachKey>,
    ) -> bool {
        if pred(self, t) {
            return true;
        }
        match &self.ast.types[t].kind.clone() {
            TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } | TypeKind::Array { sub, .. } => {
                self.walk_reach(*sub, pred, seen)
            }
            TypeKind::Struct { .. } => {
                let inst = self.get_struct_inst(t);
                if !seen.insert(ReachKey::Struct(inst)) {
                    return false;
                }
                self.any_field(t, |tc, ft| tc.walk_reach(ft, pred, seen))
            }
            TypeKind::Enum { .. } => {
                let inst = self.get_enum_inst(t);
                if !seen.insert(ReachKey::Enum(inst)) {
                    return false;
                }
                self.any_field(t, |tc, ft| tc.walk_reach(ft, pred, seen))
            }
            TypeKind::Variant { adt, variant, .. } => {
                let (adt, v) = (*adt, variant.unwrap_or(0));
                let inst = self.get_enum_inst(adt);
                if !seen.insert(ReachKey::Variant(inst, v)) {
                    return false;
                }
                self.any_field(t, |tc, ft| tc.walk_reach(ft, pred, seen))
            }
            _ => false,
        }
    }

    pub fn reaches(&mut self, t: TypeId, pred: &dyn Fn(&mut Self, TypeId) -> bool) -> bool {
        let mut seen = HashSet::new();
        self.walk_reach(t, pred, &mut seen)
    }

    pub fn holds_index_t(&mut self, t: TypeId) -> bool {
        self.reaches(t, &|tc, tid| {
            matches!(tc.ast.types[tid].kind, TypeKind::PrimInt(_)) && tc.ast.types[tid].ix.is_some()
        })
    }

    /// Whether a value of type `t` holds a plain reference or a slice,
    /// directly or in a field or element. Memoized per struct and enum
    /// instance, whose field types are fixed once made.
    pub fn holds_plain_ref(&mut self, t: TypeId) -> bool {
        let key = match self.ast.types[t].kind {
            TypeKind::Ref { len_storage, .. } => return len_storage.is_none(),
            TypeKind::Slice { .. } => return true,
            TypeKind::Array { sub, .. } => return self.holds_plain_ref(sub),
            TypeKind::Struct { .. } => (0, self.get_struct_inst(t)),
            TypeKind::Enum { .. } => (1, self.get_enum_inst(t)),
            _ => return self.any_field(t, |tc, ft| tc.holds_plain_ref(ft)),
        };
        if let Some(&b) = self.plain_ref_memo.get(&key) {
            return b;
        }
        let b = self.any_field(t, |tc, ft| tc.holds_plain_ref(ft));
        self.plain_ref_memo.insert(key, b);
        b
    }

    /// Root owners and function values are never array elements (§3.4,
    /// §7.6), so the arrays `to_bytes` takes hold neither.
    pub fn image_safe(&mut self, t: TypeId, why: &mut String) -> bool {
        match &self.ast.types[t].kind.clone() {
            TypeKind::Slice { .. } => {
                let ts = self.type_str(t);
                *why = format!("{ts} is a slice, which is an address");
                false
            }
            TypeKind::Ref {
                len_storage, pool, ..
            } => {
                if len_storage.is_none() {
                    let ts = self.type_str(t);
                    *why = format!("{ts} is a plain reference, which is an address");
                    return false;
                }
                if let Some(p) = pool {
                    let (ts, pname) = (self.type_str(t), &self.ast.vardefs[*p].name);
                    *why = format!("{ts} is measured from {pname}, not from the image");
                    return false;
                }
                true
            }
            TypeKind::Array { sub, .. } => {
                let s = *sub;
                self.image_safe(s, why)
            }
            _ => {
                for run in self.field_type_runs(t) {
                    for ft in run.into_iter().flatten() {
                        if !self.image_safe(ft, why) {
                            return false;
                        }
                    }
                }
                true
            }
        }
    }

    pub fn verifiable_elem(&mut self, t: TypeId, elem: TypeId, why: &mut String) -> bool {
        match &self.ast.types[t].kind.clone() {
            TypeKind::Ref { sub, .. } => {
                let sub = *sub;
                if !self.image_safe(t, why) {
                    return false;
                }
                if self.type_eq(sub, elem) {
                    return true;
                }
                if let TypeKind::Variant { adt, .. } = self.ast.types[sub].kind
                    && matches!(self.ast.types[elem].kind, TypeKind::Enum { .. })
                    && self.same_adt(adt, elem)
                {
                    return true;
                }
                let (ts, ps) = (self.type_str(t), self.type_str(sub));
                *why = format!(
                    "{ts} points at {ps}, not at an element of the array or one of its variants"
                );
                false
            }
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                for run in self.field_type_runs(t) {
                    for ft in run.into_iter().flatten() {
                        if !self.verifiable_elem(ft, elem, why) {
                            return false;
                        }
                    }
                }
                true
            }
            TypeKind::Array { sub, .. } => {
                let s = *sub;
                self.verifiable_elem(s, elem, why)
            }
            _ => self.image_safe(t, why),
        }
    }

    pub fn holds_rel_ref(&mut self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                self.any_field(t, |tc, ft| tc.holds_rel_ref(ft))
            }
            TypeKind::Array { sub, .. } => {
                let s = *sub;
                self.holds_rel_ref(s)
            }
            _ => false,
        }
    }

    pub fn has_default(&mut self, t: TypeId, why: &mut String) -> bool {
        match &self.ast.types[t].kind.clone() {
            TypeKind::PrimInt(_) => {
                if let Some(ix) = &self.ast.types[t].ix {
                    let ts = self.type_str(t);
                    let aname = ix
                        .arr
                        .map_or_else(|| ix.name.clone(), |a| self.ast.vardefs[a].name.clone());
                    *why = format!("{ts} has no value every state of {aname} allows");
                    return false;
                }
                true
            }
            TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::Slice { .. } => true,
            TypeKind::Ref { optional, .. } => {
                if *optional {
                    return true;
                }
                let ts = self.type_str(t);
                *why = format!("{ts} is a non-optional reference");
                false
            }
            TypeKind::Struct { .. } | TypeKind::Enum { .. } | TypeKind::Variant { .. } => {
                let mut runs = self.field_runs(t);
                if matches!(self.ast.types[t].kind, TypeKind::Enum { .. }) {
                    if runs.is_empty() {
                        let ts = self.type_str(t);
                        *why = format!("{ts} has no variants");
                        return false;
                    }
                    runs.truncate(1);
                }
                for run in runs {
                    for (i, f) in run.fields.iter().enumerate() {
                        if f.is_pad || f.default_val.is_some() {
                            continue;
                        }
                        if let Some(ft) = run.ftypes[i]
                            && !self.has_default(ft, why)
                        {
                            let fname = &f.name;
                            *why = format!("field {fname} has no declared default and {why}");
                            return false;
                        }
                    }
                }
                true
            }
            TypeKind::Array { akind, sub, .. } => {
                if *akind != ArrayKind::Fixed {
                    return true;
                }
                let s = *sub;
                self.has_default(s, why)
            }
            _ => {
                let ts = self.type_str(t);
                *why = format!("{ts} has no default value");
                false
            }
        }
    }
}
