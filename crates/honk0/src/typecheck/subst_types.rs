use crate::ast::*;
use crate::token::{ArrayKind, IntStorage};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn type_eq(&mut self, a: TypeId, b: TypeId) -> bool {
        if a == b {
            return true;
        }
        if self.ast.types[a].cq != self.ast.types[b].cq {
            return false;
        }
        // What the kinds leave to compare, read without cloning them.
        enum Next {
            Done(bool),
            Index,
            Args(Vec<TypeId>, Vec<TypeId>),
            Sub(TypeId, TypeId),
            Array(
                ArrayKind,
                TypeId,
                TypeId,
                bool,
                bool,
                Option<IntStorage>,
                Option<IntStorage>,
            ),
        }
        let next = match (&self.ast.types[a].kind, &self.ast.types[b].kind) {
            (TypeKind::PrimInt(sa), TypeKind::PrimInt(sb)) => {
                if sa == sb {
                    Next::Index
                } else {
                    Next::Done(false)
                }
            }
            (TypeKind::PrimFloat { is_f32: fa }, TypeKind::PrimFloat { is_f32: fb }) => {
                Next::Done(fa == fb)
            }
            (TypeKind::PrimBool, TypeKind::PrimBool)
            | (TypeKind::Void, TypeKind::Void)
            | (TypeKind::Fn { .. }, TypeKind::Fn { .. }) => Next::Done(true),
            (
                TypeKind::Struct {
                    st: sta, args: aa, ..
                },
                TypeKind::Struct {
                    st: stb, args: ab, ..
                },
            ) => {
                if sta == stb && aa.len() == ab.len() {
                    Next::Args(aa.clone(), ab.clone())
                } else {
                    Next::Done(false)
                }
            }
            (
                TypeKind::Enum {
                    en: ena,
                    args: aa,
                    varmode: va,
                    ..
                },
                TypeKind::Enum {
                    en: enb,
                    args: ab,
                    varmode: vb,
                    ..
                },
            ) => {
                if ena == enb && va == vb && aa.len() == ab.len() {
                    Next::Args(aa.clone(), ab.clone())
                } else {
                    Next::Done(false)
                }
            }
            (
                TypeKind::Array {
                    akind: ka,
                    sub: sa,
                    size_expr: sea,
                    len_storage: lsa,
                    ..
                },
                TypeKind::Array {
                    akind: kb,
                    sub: sb,
                    size_expr: seb,
                    len_storage: lsb,
                    ..
                },
            ) => {
                if ka == kb {
                    Next::Array(*ka, *sa, *sb, sea.is_some(), seb.is_some(), *lsa, *lsb)
                } else {
                    Next::Done(false)
                }
            }
            (TypeKind::Slice { sub: sa }, TypeKind::Slice { sub: sb }) => Next::Sub(*sa, *sb),
            (
                TypeKind::Ref {
                    sub: sa,
                    optional: oa,
                    len_storage: lsa,
                    pool: pa,
                    ..
                },
                TypeKind::Ref {
                    sub: sb,
                    optional: ob,
                    len_storage: lsb,
                    pool: pb,
                    ..
                },
            ) => {
                if oa == ob && lsa == lsb && pa == pb {
                    Next::Sub(*sa, *sb)
                } else {
                    Next::Done(false)
                }
            }
            (
                TypeKind::Variant {
                    adt: aa,
                    variant: va,
                    ..
                },
                TypeKind::Variant {
                    adt: ab,
                    variant: vb,
                    ..
                },
            ) => {
                if va == vb {
                    Next::Sub(*aa, *ab)
                } else {
                    Next::Done(false)
                }
            }
            (TypeKind::Generic { name: na, .. }, TypeKind::Generic { name: nb, .. }) => {
                Next::Done(na == nb)
            }
            _ => Next::Done(false),
        };
        match next {
            Next::Done(r) => r,
            Next::Index => self.same_index(a, b),
            Next::Args(aa, ab) => self.type_args_eq(&aa, &ab),
            Next::Sub(sa, sb) => self.type_eq(sa, sb),
            Next::Array(k, sa, sb, sea, seb, lsa, lsb) => {
                if !self.type_eq(sa, sb) {
                    return false;
                }
                match k {
                    ArrayKind::Fixed => self.array_size(a) == self.array_size(b),
                    ArrayKind::Var => {
                        lsa.unwrap_or(IntStorage::U32) == lsb.unwrap_or(IntStorage::U32)
                    }
                    ArrayKind::Limited => {
                        let xs = if sea { self.array_size(a) } else { -1 };
                        let ys = if seb { self.array_size(b) } else { -1 };
                        xs == ys
                    }
                    _ => true,
                }
            }
        }
    }

    pub fn top_const_eq(&mut self, a: TypeId, b: TypeId) -> bool {
        if self.ast.types[a].cq == self.ast.types[b].cq {
            return self.type_eq(a, b);
        }
        let ca = self.ast.types[a].cq;
        let cb = self.ast.types[b].cq;
        self.ast.types[a].cq = false;
        self.ast.types[b].cq = false;
        let res = self.type_eq(a, b);
        self.ast.types[a].cq = ca;
        self.ast.types[b].cq = cb;
        res
    }

    pub fn type_args_eq(&mut self, a: &[TypeId], b: &[TypeId]) -> bool {
        a.len() == b.len() && a.iter().zip(b.iter()).all(|(&x, &y)| self.type_eq(x, y))
    }

    pub fn same_adt(&mut self, a: TypeId, b: TypeId) -> bool {
        match (
            self.ast.types[a].kind.clone(),
            self.ast.types[b].kind.clone(),
        ) {
            (
                TypeKind::Enum {
                    en: ena, args: aa, ..
                },
                TypeKind::Enum {
                    en: enb, args: ab, ..
                },
            ) => ena == enb && self.type_args_eq(&aa, &ab),
            _ => false,
        }
    }

    pub fn bindings_eq(&mut self, a: &[(String, TypeId)], b: &[(String, TypeId)]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        for (n, t) in a {
            let mut same = false;
            for (m, u) in b {
                if m == n {
                    same = self.type_eq(*t, *u);
                    break;
                }
            }
            if !same {
                return false;
            }
        }
        true
    }

    pub fn lookup_binding(&self, name: &str) -> Option<TypeId> {
        let mut sp_opt = self.frames.last().and_then(|f| f.lexspec);
        while let Some(sp) = sp_opt {
            for (n, t) in &self.ast.fnspecs[sp].bindings {
                if n == name {
                    return Some(*t);
                }
            }
            sp_opt = self.ast.fnspecs[sp].lex_parent;
        }
        None
    }

    pub fn lookup_type_param(&self, name: &str, fn_out: &mut Option<FnValBind>) -> Option<TypeId> {
        *fn_out = None;
        let mut sp_opt = self.frames.last().and_then(|f| f.lexspec);
        while let Some(sp) = sp_opt {
            for (n, fv) in &self.ast.fnspecs[sp].fn_vals {
                if n == name {
                    *fn_out = Some(fv.clone());
                    return None;
                }
            }
            for (n, t) in &self.ast.fnspecs[sp].bindings {
                if n == name {
                    return Some(*t);
                }
            }
            sp_opt = self.ast.fnspecs[sp].lex_parent;
        }
        None
    }

    /// A static-function parameter's argument where a type argument goes:
    /// a block-local struct or enum takes on its enclosing functions'
    /// static-function arguments as part of its identity (language §3.2),
    /// told apart by the function each names.
    fn fn_value_identity(&mut self, name: &str, line: crate::diag::Line) -> Option<TypeId> {
        if self.bindonly
            || self.frames.is_empty()
            || self
                .ownexclude
                .as_ref()
                .is_some_and(|oe| oe.iter().any(|g| g.name == name))
        {
            return None;
        }
        let mut fb = None;
        self.lookup_type_param(name, &mut fb);
        let fb = fb?;
        let mut shown = match (fb.named, fb.fv) {
            (Some(f), _) => self.ast.functions[f].qname.clone(),
            (None, Some(v)) => format!("fn@{v}"),
            (None, None) => return None,
        };
        if let Some(env) = fb.env {
            shown = format!("{shown}@{env}");
        }
        Some(self.ast.new_type(
            TypeKind::Generic {
                name: shown,
                ns: FN_IDENTITY_NS.to_string(),
                args: Vec::new(),
                varmode: false,
                expansion_binding: 0,
                expansion_error: String::new(),
            },
            line,
        ))
    }

    pub fn subst(&mut self, t: TypeId) -> TypeId {
        let cq = self.ast.types[t].cq;
        let n = self.subst_raw(t);
        if cq && !self.ast.types[n].cq {
            self.ast.const_of(n)
        } else {
            n
        }
    }

    pub fn subst_raw(&mut self, t: TypeId) -> TypeId {
        let line = self.ast.types[t].line;
        let cq = self.ast.types[t].cq;
        match self.ast.types[t].kind.clone() {
            TypeKind::Generic {
                name,
                args,
                varmode,
                expansion_error,
                ..
            } => {
                if !expansion_error.is_empty() {
                    self.error_line(line, expansion_error);
                }
                let Some(b) = self.lookup_binding_outer(&name) else {
                    return self.fn_value_identity(&name, line).unwrap_or(t);
                };
                if !args.is_empty() {
                    self.error_line(
                        line,
                        format!("generic parameter {name} takes no type arguments"),
                    );
                }
                if varmode {
                    let TypeKind::Enum {
                        en,
                        args: eargs,
                        varmode: evm,
                        ..
                    } = self.ast.types[b].kind.clone()
                    else {
                        let bs = self.type_str(b);
                        self.error_line(
                            line,
                            format!("variable mode (..) requires an ADT type, not {bs}"),
                        );
                    };
                    if evm {
                        return b;
                    }
                    return self.ast.enum_of(en, eargs, true, line);
                }
                b
            }
            TypeKind::Struct { st, args, .. } => {
                let Some(sargs) = self.subst_args(&args) else {
                    return t;
                };
                self.ast.struct_of(st, sargs, line)
            }
            TypeKind::Enum {
                en, args, varmode, ..
            } => {
                let Some(sargs) = self.subst_args(&args) else {
                    return t;
                };
                self.ast.enum_of(en, sargs, varmode, line)
            }
            TypeKind::Array {
                akind,
                sub,
                size_expr,
                len_storage,
                size,
            } => {
                let ssub = self.subst(sub);
                if ssub == sub {
                    return t;
                }
                self.ast.new_type(
                    TypeKind::Array {
                        akind,
                        sub: ssub,
                        size_expr,
                        len_storage,
                        size,
                    },
                    line,
                )
            }
            TypeKind::Slice { sub } => {
                let ssub = self.subst(sub);
                if ssub == sub {
                    return t;
                }
                let n = self.ast.slice_of(ssub, line);
                self.ast.types[n].cq = cq;
                n
            }
            TypeKind::Ref {
                sub,
                optional,
                len_storage,
                pool_name,
                pool_ns,
                pool,
            } => {
                let ssub = self.subst(sub);
                if ssub == sub {
                    return t;
                }
                if let TypeKind::Ref {
                    sub: inner_sub,
                    optional: inner_opt,
                    len_storage: inner_ls,
                    pool_name: inner_pname,
                    pool_ns: inner_pns,
                    pool: inner_pool,
                } = self.ast.types[ssub].kind.clone()
                    && len_storage.is_none()
                {
                    if !optional {
                        return self.load_type(ssub);
                    }
                    if inner_opt {
                        return ssub;
                    }
                    let inner_cq = self.ast.types[ssub].cq;
                    let n = self.ast.new_type(
                        TypeKind::Ref {
                            sub: inner_sub,
                            optional: true,
                            len_storage: inner_ls,
                            pool_name: inner_pname,
                            pool_ns: inner_pns,
                            pool: inner_pool,
                        },
                        line,
                    );
                    self.ast.types[n].cq = inner_cq;
                    return n;
                }
                let n = self.ast.new_type(
                    TypeKind::Ref {
                        sub: ssub,
                        optional,
                        len_storage,
                        pool_name,
                        pool_ns,
                        pool,
                    },
                    line,
                );
                self.ast.types[n].cq = cq;
                self.ast.types[n].excl = self.ast.types[t].excl;
                if self.ast.surface.append_refs.contains(&t) {
                    self.ast.surface.append_refs.insert(n);
                }
                n
            }
            TypeKind::Variant { adt, name, .. } => {
                let sadt = self.subst(adt);
                if sadt == adt {
                    return t;
                }
                let TypeKind::Enum { en, .. } = self.ast.types[sadt].kind else {
                    let s = self.type_str(sadt);
                    let at = self.ast.types[adt].line;
                    self.error_line(at, format!("variant type of non-ADT type {s}"));
                };
                let Some(found) = self.ast.enums[en].variant_index(&name) else {
                    if self.ast.enums[en].broken {
                        self.abandon();
                    }
                    let ename = self.ast.enums[en].name.clone();
                    self.error_line(line, format!("enum {ename} has no variant named {name}"));
                };
                let n = self.ast.variant_of(sadt, name, line);
                if let TypeKind::Variant { variant, .. } = &mut self.ast.types[n].kind {
                    *variant = Some(found);
                }
                n
            }
            TypeKind::Fn {
                has_sig,
                args,
                rets,
            } => {
                let sargs = self.subst_args(&args);
                let srets = self.subst_args(&rets);
                if sargs.is_none() && srets.is_none() {
                    return t;
                }
                self.ast.new_type(
                    TypeKind::Fn {
                        has_sig,
                        args: sargs.unwrap_or(args),
                        rets: srets.unwrap_or(rets),
                    },
                    line,
                )
            }
            _ => t,
        }
    }

    pub fn subst_args(&mut self, args: &[TypeId]) -> Option<Vec<TypeId>> {
        let mut changed = false;
        let mut out = Vec::with_capacity(args.len());
        for &a in args {
            let s = self.subst(a);
            changed |= s != a;
            out.push(s);
        }
        if changed { Some(out) } else { None }
    }

    pub fn with_bindings<R, F: FnOnce(&mut Self) -> R>(
        &mut self,
        b: Vec<(String, TypeId)>,
        f: F,
    ) -> R {
        let save_b = self.extrabindings.replace(b);
        let save_o = std::mem::replace(&mut self.bindonly, true);
        let res = f(self);
        self.extrabindings = save_b;
        self.bindonly = save_o;
        res
    }

    pub fn each_default_in_place<F: FnMut(&mut Self, Frame)>(&mut self, mut f: F) {
        let mut i = self.frames.len() as isize - 1;
        while i > 0 {
            let fr = self.frames[i as usize].clone();
            if fr.isdefault {
                f(self, fr);
                i -= 1;
            } else if fr.lexframe >= 0 {
                i = fr.lexframe.min(i - 1);
            } else {
                break;
            }
        }
    }
}
