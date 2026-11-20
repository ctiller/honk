use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
    // Share field mapping and binding rules between struct and variant literals.
    fn infer_literal_args(
        &mut self,
        n: NodeId,
        inits: &[FieldInit],
        fields: &[Field],
        generics: &[GenericParam],
        owner: &str,
    ) -> Vec<TypeId> {
        let source_indices = self.ast.nodes[n].source_field_indices.clone();
        let written: Vec<FieldInit> = if source_indices.is_empty() {
            inits.to_vec()
        } else {
            let mut w = Vec::new();
            for idx in source_indices {
                let fname = &fields[idx].name;
                for fi in inits {
                    if &fi.name == fname {
                        w.push(fi.clone());
                    }
                }
            }
            w
        };
        let mut b: Vec<(String, TypeId)> = Vec::new();
        // An enclosing function's parameter a block-local type takes on
        // means what the enclosing instance binds, never what its fields'
        // values suggest (language §3.2).
        for g in generics.iter().filter(|g| g.captured) {
            let line = self.ast.nodes[n].line;
            let gt = self.ast.new_type(
                TypeKind::Generic {
                    name: g.name.clone(),
                    ns: String::new(),
                    args: Vec::new(),
                    varmode: false,
                    expansion_binding: 0,
                    expansion_error: String::new(),
                },
                line,
            );
            let bound = self.subst(gt);
            if bound != gt {
                b.push((g.name.clone(), bound));
            }
        }
        let named = !written.is_empty() && !written[0].name.is_empty();
        let mut pos = 0usize;
        for fi in written {
            let field = if named {
                fields
                    .iter()
                    .find(|f2| !f2.is_pad && f2.name == fi.name)
                    .cloned()
            } else {
                while pos < fields.len() && fields[pos].is_pad {
                    pos += 1;
                }
                if pos < fields.len() {
                    let f = fields[pos].clone();
                    pos += 1;
                    Some(f)
                } else {
                    None
                }
            };
            let Some(field) = field else {
                continue;
            };
            if matches!(self.ast.nodes[fi.val].kind, NodeKind::SelfRef) {
                continue;
            }
            let av = self.check_v(fi.val, None);
            self.ast.nodes[fi.val].expr_type = av.ty;
            self.judge_cast_at(fi.val, None, &av);
            if let Some(nt) = self.natural_type(&av) {
                let fty = field.ty.unwrap();
                if !self.bind_types(fty, nt, &mut b)
                    && matches!(self.ast.types[fty].kind, TypeKind::Slice { .. })
                {
                    let at = match self.ast.types[nt].ref_sub() {
                        Some(sub) if self.ast.types[nt].is_plain_ref() => sub,
                        _ => nt,
                    };
                    if let (TypeKind::Slice { sub: fs }, TypeKind::Array { sub: asub, .. }) =
                        (&self.ast.types[fty].kind, &self.ast.types[at].kind)
                    {
                        let (fs, asub) = (*fs, *asub);
                        self.bind_types(fs, asub, &mut b);
                    }
                }
            }
        }
        let mut infer_args = Vec::new();
        for g in generics {
            let bound = b.iter().find(|(n, _)| n == &g.name).map(|(_, bt)| *bt);
            let Some(bound_ty) = bound else {
                self.error(
                    n,
                    format!(
                        "cannot infer generic parameter {} of {}; use {}<...> {{ }}",
                        g.name, owner, owner
                    ),
                );
            };
            infer_args.push(bound_ty);
        }
        infer_args
    }

    pub fn check_struct_lit(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let (ty, mut inits) = match &self.ast.nodes[n].kind {
            NodeKind::StructLit { ty, inits, .. } => (*ty, inits.clone()),
            _ => unreachable!(),
        };
        self.expand_initializers(&mut inits);
        if let NodeKind::StructLit {
            inits: ref mut node_inits,
            ..
        } = self.ast.nodes[n].kind
        {
            *node_inits = inits.clone();
        }
        let expandednamed = !inits.is_empty() && !inits[0].name.is_empty();
        for fi in &inits {
            if expandednamed != !fi.name.is_empty() {
                self.error(
                    fi.val,
                    "struct literal mixes named and positional initializers",
                );
            }
        }
        self.ast.nodes[n].field_indices.clear();
        self.ast.nodes[n].sinst = None;
        self.ast.nodes[n].einst = None;
        self.ast.nodes[n].variant = None;
        if !self.ast.nodes[n].implicit {
            self.const_names_in(ty);
        }
        let mut t = self.subst(ty);

        if let TypeKind::Variant {
            mut adt,
            name,
            variant,
            ..
        } = self.ast.types[t].kind.clone()
        {
            if !matches!(self.ast.types[adt].kind, TypeKind::Enum { .. }) {
                self.error(
                    n,
                    format!("variant literal of non-ADT type {}", self.type_str(adt)),
                );
            }
            let TypeKind::Enum {
                en, args, varmode, ..
            } = self.ast.types[adt].kind.clone()
            else {
                unreachable!();
            };
            let Some(vi) = self.ast.enums[en].variant_index(&name) else {
                if self.ast.enums[en].broken {
                    self.abandon();
                }
                let owner = self.ast.enums[en].name.clone();
                self.error(n, format!("enum {owner} has no variant named {name}"));
            };
            let generics = self.ast.enums[en].generics.clone();
            if args.is_empty() && !generics.is_empty() {
                let context = expected.map(|exp| match self.ast.types[exp].kind {
                    TypeKind::Variant { adt, .. } => adt,
                    _ => exp,
                });
                let contextual = context.and_then(|exp| match &self.ast.types[exp].kind {
                    TypeKind::Enum {
                        en: other, args, ..
                    } if *other == en && args.len() == generics.len() => Some(args.clone()),
                    _ => None,
                });
                let inferred = if let Some(args) = contextual {
                    args
                } else {
                    let fields = self.ast.enums[en].variants[vi].fields.clone();
                    let owner = self.ast.enums[en].name.clone();
                    self.infer_literal_args(n, &inits, &fields, &generics, &owner)
                };
                let line = self.ast.nodes[n].line;
                adt = self.ast.enum_of(en, inferred, varmode, line);
                let original = self.ast.types[t].clone();
                t = self.ast.variant_of(adt, name.clone(), line);
                self.ast.types[t].kind = TypeKind::Variant {
                    adt,
                    name: name.clone(),
                    variant: Some(vi),
                };
                self.ast.types[t].cq = original.cq;
                self.ast.types[t].excl = original.excl;
                self.ast.types[t].tracked = original.tracked;
                self.ast.types[t].alias_use = original.alias_use;
                self.ast.types[t].ix = original.ix;
                self.ast.types[t].effects = original.effects;
            }
            let ei = self.get_enum_inst(adt);
            let en_id = self.ast.enuminsts[ei].en;
            let vi = variant.unwrap_or(vi);
            self.ast.nodes[n].einst = Some(ei);
            self.ast.nodes[n].variant = Some(vi);
            let same = expected.is_some_and(|exp| {
                matches!(self.ast.types[exp].kind, TypeKind::Enum { .. }) && self.same_adt(exp, adt)
            });
            let mut v = Val {
                ty: Some(if same { expected.unwrap() } else { t }),
                ..Default::default()
            };
            let fields = self.ast.enums[en_id].variants[vi].fields.clone();
            let vftypes = self.ast.enuminsts[ei].vftypes[vi].clone();
            let en_name = self.ast.enums[en_id].name.clone();
            let ftypes: Vec<TypeId> = vftypes.iter().map(|opt| opt.unwrap_or(0)).collect();
            let deep = self.check_inits(n, &fields, &ftypes, &en_name, v.ty.unwrap());
            let tr = self.temp_root();
            v.set(Some(tr), false, None, false);
            self.holder_from_lit(&mut v, &deep);
            return v;
        }

        if let TypeKind::Struct { st, mut args, .. } = self.ast.types[t].kind.clone() {
            let st_generics = self.ast.structs[st].generics.clone();
            if args.is_empty()
                && !st_generics.is_empty()
                && let Some(exp) = expected
                && let TypeKind::Struct {
                    st: expected_st,
                    args: expected_args,
                    ..
                } = self.ast.types[exp].kind.clone()
                && expected_st == st
                && expected_args.len() == st_generics.len()
            {
                args = expected_args;
                t = self.ast.struct_of(st, args.clone(), self.ast.nodes[n].line);
            }
            if args.is_empty() && !st_generics.is_empty() {
                let fields = self.ast.structs[st].fields.clone();
                let owner = self.ast.structs[st].name.clone();
                let infer_args = self.infer_literal_args(n, &inits, &fields, &st_generics, &owner);
                t = self.ast.struct_of(st, infer_args, self.ast.nodes[n].line);
            }
            let inst_id = self.get_struct_inst(t);
            self.ast.nodes[n].sinst = Some(inst_id);
            let st_is_root = self.ast.structs[st].is_root;
            let st_fields = self.ast.structs[st].fields.clone();
            let st_name = self.ast.structs[st].name.clone();
            let inst_ftypes = self.ast.structinsts[inst_id].ftypes.clone();
            if st_is_root {
                if self.rootinit != Some(n) || self.rootowner.is_none() {
                    self.error(
                        n,
                        "a root owner must be constructed directly at its declaration",
                    );
                }
                let ro = self.rootowner.unwrap();
                self.ast.vardefs[ro].ty = Some(t);
                for (i, &ft) in inst_ftypes.iter().enumerate() {
                    if ft.is_some() {
                        self.root_component(ro, t, i as i32);
                    }
                }
            }
            let ftypes: Vec<TypeId> = inst_ftypes.iter().map(|opt| opt.unwrap_or(0)).collect();
            let deep = self.check_inits(n, &st_fields, &ftypes, &st_name, t);
            let mut v = Val {
                ty: Some(t),
                ..Default::default()
            };
            let tr = self.temp_root();
            v.set(Some(tr), false, None, false);
            self.holder_from_lit(&mut v, &deep);
            return v;
        }
        self.error(
            n,
            format!(
                "cannot construct a value of type {} with a literal",
                self.type_str(t)
            ),
        );
    }
}
