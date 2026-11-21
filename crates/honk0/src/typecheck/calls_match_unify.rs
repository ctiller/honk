use crate::ast::types::fits_int_storage;
use crate::ast::*;
use crate::token::ArrayKind;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn natural_type(&mut self, av: &Val) -> Option<TypeId> {
        if av.emptyarr || av.isnull {
            return None;
        }
        if av.strlit {
            return Some(self.cu8slice);
        }
        av.ty
    }

    pub fn unify_arg(
        &mut self,
        pt: TypeId,
        av: &mut Val,
        b: &mut Vec<(String, TypeId)>,
        tier: &mut i32,
        declaration: Option<FnId>,
    ) -> Option<TypeId> {
        let nbind = b.len();
        if let Some(ct) = self.unify_arg_raw(pt, av, b, tier, declaration) {
            return Some(ct);
        }
        if let Some(av_ty) = av.ty
            && self.is_plain_ref(av_ty)
        {
            b.truncate(nbind);
            let mut dv = self.decay_ref(av);
            if let Some(ct) = self.unify_arg_raw(pt, &mut dv, b, tier, None) {
                return Some(ct);
            }
        }
        None
    }

    pub fn unify_arg_raw(
        &mut self,
        pt: TypeId,
        av: &mut Val,
        b: &mut Vec<(String, TypeId)>,
        tier: &mut i32,
        declaration: Option<FnId>,
    ) -> Option<TypeId> {
        let written = pt;
        let pt_subst = self.subst(pt);
        // Reuse fitting's substitution, before candidate-inferred bindings.
        // Unresolved generic instances remain speculative during selection.
        if let Some(sf) = declaration
            && !self.has_generics(pt_subst)
        {
            let concrete = self.decl_type(written, pt_subst);
            self.validate_type(concrete, self.ast.functions[sf].line, ValidPos::Param);
        }
        let own = |tc: &mut TypeCheck<'_>, b: &mut [(String, TypeId)]| -> Option<TypeId> {
            let ct = tc.subst_own(pt_subst, b);
            Some(tc.decl_type(written, ct))
        };
        if av.isnull {
            let ct = own(self, b)?;
            if self.has_generics(ct) || !self.is_optional(ct) {
                return None;
            }
            *tier = (*tier).max(2);
            return Some(ct);
        }
        if av.emptyarr {
            let ct = own(self, b)?;
            if self.has_generics(ct)
                || !matches!(
                    self.ast.types[ct].kind,
                    TypeKind::Array { .. } | TypeKind::Slice { .. }
                )
            {
                return None;
            }
            *tier = (*tier).max(2);
            return Some(ct);
        }
        if (av.lvalue || av.storagebranches)
            && matches!(
                self.ast.types[pt_subst].kind,
                TypeKind::Ref {
                    len_storage: None,
                    ..
                }
            )
            && !matches!(
                av.ty.map(|t| &self.ast.types[t].kind),
                Some(TypeKind::Ref { .. })
            )
        {
            let mut rv = av.clone();
            let st = self.storage_type(av).unwrap();
            rv.ty = Some(self.ast.ref_to(st, self.ast.types[pt_subst].line, false));
            rv.lvalue = false;
            return self.unify_arg_raw(pt, &mut rv, b, tier, None);
        }
        // A temporary passed down to a const reference parameter (§9.2).
        if self.temp_binds_const_ref(av, pt_subst) {
            let mut rv = av.clone();
            let st = av.ty.unwrap();
            rv.ty = Some(self.ast.ref_to(st, self.ast.types[pt_subst].line, false));
            return self.unify_arg_raw(pt, &mut rv, b, tier, None);
        }
        let at = self.natural_type(av)?;
        let hadgen = self.has_generics(pt_subst);
        if hadgen
            && !self.bind_types(pt_subst, at, b)
            && matches!(self.ast.types[pt_subst].kind, TypeKind::Slice { .. })
            && matches!(self.ast.types[at].kind, TypeKind::Array { .. })
        {
            let pt_sub = self.ast.types[pt_subst].slice_sub().unwrap();
            let at_sub = self.ast.types[at].array_sub().unwrap();
            self.bind_types(pt_sub, at_sub, b);
        }
        let ct = own(self, b)?;
        if self.has_generics(ct) {
            return None;
        }
        if self.top_const_eq(at, ct) {
            if hadgen {
                *tier = (*tier).max(1);
            }
            return Some(ct);
        }
        let mut tmp = av.clone();
        let mut tofloat =
            self.is_int_t(at) && matches!(self.ast.types[ct].kind, TypeKind::PrimFloat { .. });
        if av.litelems
            && let Some(lt) = self.lit_elems_at(av, ct, &mut tofloat, None)
        {
            tmp.ty = Some(lt);
        }
        if !self.fits_at(&mut tmp, ct) {
            return None;
        }
        *tier = (*tier).max(if tofloat { MatchInfo::INTTOFLOAT } else { 2 });
        Some(ct)
    }

    pub fn lit_elems_at(
        &mut self,
        av: &Val,
        dt: TypeId,
        tofloat: &mut bool,
        why: Option<&mut String>,
    ) -> Option<TypeId> {
        let leaf = self.array_leaf(av.ty.unwrap());
        let mut d = dt;
        let mut t = av.ty.unwrap();
        while matches!(self.ast.types[t].kind, TypeKind::Array { .. }) {
            if !matches!(
                self.ast.types[t].kind,
                TypeKind::Array {
                    akind: ArrayKind::Fixed | ArrayKind::Var,
                    ..
                }
            ) {
                return None;
            }
            match self.ast.types[d].kind {
                TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => d = sub,
                _ => return None,
            }
            match self.ast.types[t].kind {
                TypeKind::Array { sub, .. } => t = sub,
                _ => break,
            }
        }
        if let TypeKind::PrimInt(is) = self.ast.types[d].kind {
            if !matches!(self.ast.types[leaf].kind, TypeKind::PrimInt(_)) {
                return None;
            }
            if !fits_int_storage(av.litlo, false, is) || !fits_int_storage(av.lithi, false, is) {
                if let Some(why_str) = why {
                    let d_str = self.type_str(d);
                    *why_str = if av.litlo == av.lithi {
                        format!("constant {} does not fit {d_str}", av.litlo)
                    } else {
                        format!(
                            "its constants {} to {} do not all fit {d_str}",
                            av.litlo, av.lithi
                        )
                    };
                }
                return None;
            }
        } else if matches!(self.ast.types[d].kind, TypeKind::PrimFloat { .. }) {
            if !matches!(
                self.ast.types[leaf].kind,
                TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }
            ) {
                return None;
            }
            *tofloat = matches!(self.ast.types[leaf].kind, TypeKind::PrimInt(_));
        } else {
            return None;
        }

        fn rebuild(tc: &mut TypeCheck<'_>, t: TypeId, d: TypeId) -> TypeId {
            let mut kind = tc.ast.types[t].kind.clone();
            let TypeKind::Array { sub, .. } = &mut kind else {
                return d;
            };
            *sub = rebuild(tc, *sub, d);
            tc.ast.new_type(kind, tc.ast.types[t].line)
        }
        Some(rebuild(self, av.ty.unwrap(), d))
    }

    pub fn has_generics(&self, t: TypeId) -> bool {
        match &self.ast.types[t].kind {
            TypeKind::Generic { ns, .. } => ns != FN_IDENTITY_NS,
            TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
                args.iter().any(|&a| self.has_generics(a))
            }
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
                self.has_generics(*sub)
            }
            TypeKind::Variant { adt, .. } => self.has_generics(*adt),
            TypeKind::Fn { args, rets, .. } => {
                args.iter().any(|&a| self.has_generics(a))
                    || rets.iter().any(|&r| self.has_generics(r))
            }
            _ => false,
        }
    }

    pub fn bind_types(&mut self, pt: TypeId, at: TypeId, b: &mut Vec<(String, TypeId)>) -> bool {
        match &self.ast.types[pt].kind.clone() {
            TypeKind::Generic { name, varmode, .. } => {
                let mut bindto = at;
                if *varmode {
                    if !matches!(self.ast.types[at].kind, TypeKind::Enum { .. }) {
                        return false;
                    }
                    if let TypeKind::Enum {
                        en,
                        args,
                        varmode: at_vm,
                        ..
                    } = &self.ast.types[at].kind
                        && *at_vm
                    {
                        let (en, args, line) = (*en, args.clone(), self.ast.types[at].line);
                        bindto = self.ast.enum_of(en, args, false, line);
                    }
                }
                for (n, t) in b.iter() {
                    if n == name {
                        return self.type_eq(*t, bindto);
                    }
                }
                b.push((name.clone(), bindto));
                true
            }
            TypeKind::Struct { st, args, .. } => {
                let (at_st, at_args) = match &self.ast.types[at].kind {
                    TypeKind::Struct { st: s, args: a, .. } => (*s, a.clone()),
                    _ => return false,
                };
                if at_st != *st || at_args.len() != args.len() {
                    return false;
                }
                for i in 0..args.len() {
                    if !self.bind_types(args[i], at_args[i], b) {
                        return false;
                    }
                }
                true
            }
            TypeKind::Enum { en, args, .. } => {
                let (at_en, at_args) = match &self.ast.types[at].kind {
                    TypeKind::Enum { en: e, args: a, .. } => (*e, a.clone()),
                    _ => return false,
                };
                if at_en != *en || at_args.len() != args.len() {
                    return false;
                }
                for i in 0..args.len() {
                    if !self.bind_types(args[i], at_args[i], b) {
                        return false;
                    }
                }
                true
            }
            TypeKind::Array { akind, sub, .. } => {
                let (at_akind, at_sub) = match self.ast.types[at].kind {
                    TypeKind::Array {
                        akind: k, sub: s, ..
                    } => (k, s),
                    _ => return false,
                };
                if at_akind != *akind {
                    return false;
                }
                self.bind_types(*sub, at_sub, b)
            }
            TypeKind::Slice { sub } => {
                let at_sub = match self.ast.types[at].kind {
                    TypeKind::Slice { sub: s } => s,
                    _ => return false,
                };
                self.bind_types(*sub, at_sub, b)
            }
            TypeKind::Ref { sub, .. } => {
                let at_sub = match self.ast.types[at].kind {
                    TypeKind::Ref { sub: s, .. } => s,
                    _ => return false,
                };
                self.bind_types(*sub, at_sub, b)
            }
            TypeKind::Variant { name, adt, .. } => {
                let (at_name, at_adt) = match &self.ast.types[at].kind {
                    TypeKind::Variant {
                        name: n, adt: a, ..
                    } => (n.clone(), *a),
                    _ => return false,
                };
                if &at_name != name {
                    return false;
                }
                self.bind_types(*adt, at_adt, b)
            }
            _ => self.type_eq(pt, at),
        }
    }

    pub fn subst_own(&mut self, pt: TypeId, b: &mut [(String, TypeId)]) -> TypeId {
        let bindings = b.to_vec();
        self.with_bindings(bindings, |tc| tc.subst(pt))
    }
}
