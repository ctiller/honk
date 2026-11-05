use crate::ast::*;

use super::state::*;

impl<'a> TypeCheck<'a> {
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
            adt, name, variant, ..
        } = self.ast.types[t].kind.clone()
        {
            if !matches!(self.ast.types[adt].kind, TypeKind::Enum { .. }) {
                self.error(
                    n,
                    format!("variant literal of non-ADT type {}", self.type_str(adt)),
                );
            }
            let ei = self.get_enum_inst(adt);
            let en_id = self.ast.enuminsts[ei].en;
            let vi = variant.unwrap_or_else(|| self.ast.enums[en_id].find_variant(&name).unwrap());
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
            if let NodeKind::StructLit {
                inits: ref mut node_inits,
                ..
            } = self.ast.nodes[n].kind
            {
                *node_inits = inits;
            }
            return v;
        }

        if let TypeKind::Struct { st, args, .. } = self.ast.types[t].kind.clone() {
            let st_generics = self.ast.structs[st].generics.clone();
            if args.is_empty() && !st_generics.is_empty() {
                let source_indices = self.ast.nodes[n].source_field_indices.clone();
                let written: Vec<FieldInit> = if source_indices.is_empty() {
                    inits.clone()
                } else {
                    let mut w = Vec::new();
                    for idx in source_indices {
                        let fname = &self.ast.structs[st].fields[idx].name;
                        for fi in &inits {
                            if &fi.name == fname {
                                w.push(fi.clone());
                            }
                        }
                    }
                    w
                };
                let mut b: Vec<(String, TypeId)> = Vec::new();
                let named = !written.is_empty() && !written[0].name.is_empty();
                let mut pos = 0usize;
                for fi in written {
                    let field = if named {
                        self.ast.structs[st]
                            .fields
                            .iter()
                            .find(|f2| !f2.is_pad && f2.name == fi.name)
                            .cloned()
                    } else {
                        while pos < self.ast.structs[st].fields.len()
                            && self.ast.structs[st].fields[pos].is_pad
                        {
                            pos += 1;
                        }
                        if pos < self.ast.structs[st].fields.len() {
                            let f = self.ast.structs[st].fields[pos].clone();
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
                            let at = if self.ast.types[nt].is_plain_ref() {
                                if let TypeKind::Ref { sub, .. } = self.ast.types[nt].kind {
                                    sub
                                } else {
                                    nt
                                }
                            } else {
                                nt
                            };
                            if let (
                                TypeKind::Slice { sub: fs },
                                TypeKind::Array { sub: asub, .. },
                            ) = (&self.ast.types[fty].kind, &self.ast.types[at].kind)
                            {
                                let (fs, asub) = (*fs, *asub);
                                self.bind_types(fs, asub, &mut b);
                            }
                        }
                    }
                }
                let mut infer_args = Vec::new();
                let st_name = self.ast.structs[st].name.clone();
                for g in &st_generics {
                    let bound = b.iter().find(|(n, _)| n == &g.name).map(|(_, bt)| *bt);
                    let Some(bound_ty) = bound else {
                        self.error(
                            n,
                            format!(
                                "cannot infer generic parameter {} of {}; use {}<...> {{ }}",
                                g.name, st_name, st_name
                            ),
                        );
                    };
                    infer_args.push(bound_ty);
                }
                let line = self.ast.nodes[n].line;
                t = self.ast.struct_of(st, infer_args, line);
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
            if let NodeKind::StructLit {
                inits: ref mut node_inits,
                ..
            } = self.ast.nodes[n].kind
            {
                *node_inits = inits;
            }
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
