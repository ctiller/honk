use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn lookup_binding_outer(&self, name: &str) -> Option<TypeId> {
        if let Some(ebs) = &self.extrabindings {
            for (n, t) in ebs {
                if n == name {
                    return Some(*t);
                }
            }
        }
        if let Some(oe) = &self.ownexclude {
            for g in oe {
                if g.name == name {
                    return None;
                }
            }
        }
        if self.bindonly || self.frames.is_empty() {
            return None;
        }
        if let Some(t) = self.captured_type(name) {
            return Some(t);
        }
        self.lookup_binding(name)
    }

    /// The type of the variable in scope whose declaration captures it as
    /// `name` (`var<T> x`, language §4.4).
    fn captured_type(&self, name: &str) -> Option<TypeId> {
        if self.ast.surface.decl_type_caps.is_empty() {
            return None;
        }
        let base = self.frames.last().map_or(0, |f| f.varbase);
        for &d in self.vars[base.min(self.vars.len())..].iter().rev() {
            let Some(vd) = self.ast.vardefs[d].decl else {
                continue;
            };
            let NodeKind::VarDecl { names, .. } = &self.ast.nodes[vd].kind else {
                continue;
            };
            let Some(caps) = self
                .ast
                .surface
                .decl_type_caps
                .get(&self.ast.nodes[vd].line)
            else {
                continue;
            };
            let own = &self.ast.vardefs[d].name;
            if caps
                .iter()
                .any(|(i, c)| c == name && names.get(*i) == Some(own))
            {
                return self.ast.vardefs[d].ty;
            }
        }
        None
    }

    pub fn bind_generics(
        &mut self,
        generics: &[GenericParam],
        args: &[TypeId],
        what: &str,
        name: &str,
        l: Line,
    ) -> Vec<(String, TypeId)> {
        if args.len() != generics.len() {
            self.error_line(
                l,
                format!(
                    "{what} {name} takes {} type argument(s), {} given",
                    generics.len(),
                    args.len()
                ),
            );
        }
        generics
            .iter()
            .zip(args.iter())
            .map(|(g, &a)| (g.name.clone(), a))
            .collect()
    }

    pub fn limit_nested_insts(&mut self, t: TypeId) {
        let decl = |ast: &Ast, tid: TypeId| match &ast.types[tid].kind {
            TypeKind::Struct { st, .. } => (0, *st),
            TypeKind::Enum { en, .. } => (1, *en),
            _ => (2, 0),
        };
        let target = decl(self.ast, t);
        let nested: Vec<TypeId> = self
            .typechain
            .iter()
            .copied()
            .filter(|&c| decl(self.ast, c) == target)
            .collect();
        if nested.len() < MAXNESTEDSPECS {
            return;
        }
        let qname = match &self.ast.types[t].kind {
            TypeKind::Struct { st, .. } => self.ast.structs[*st].qname.clone(),
            TypeKind::Enum { en, .. } => self.ast.enums[*en].qname.clone(),
            _ => String::new(),
        };
        let mut s = "instantiating ".to_string();
        self.dump_short(&mut s, t);
        s.push_str(&format!(" would chain more than {MAXNESTEDSPECS} instantiations of {qname}, each needed by the one before ("));
        for &item in nested.iter().take(3) {
            self.dump_short(&mut s, item);
            s.push_str(", ");
        }
        s.push_str("...): a generic type must reach a finite set of instantiations (§3.2)");
        let line = self.ast.types[t].line;
        self.error_line(line, s);
    }

    /// "`pad` is forbidden on root struct declarations" (§3.4), generic
    /// ones included.
    pub fn no_root_struct_pads(&mut self) {
        for st in 0..self.ast.structs.len() {
            let s = &self.ast.structs[st];
            if !s.is_root {
                continue;
            }
            if let Some(p) = s.fields.iter().find(|f| f.is_pad) {
                let at = if p.line.line > 0 { p.line } else { s.line };
                self.error_line(
                    at,
                    "root structs have no packed byte layout; padding belongs inside a component",
                );
            }
        }
    }

    pub fn get_struct_inst(&mut self, t: TypeId) -> StructInstId {
        let (st, args, inst_opt) = match &self.ast.types[t].kind {
            TypeKind::Struct { st, args, inst } => (*st, args.clone(), *inst),
            _ => unreachable!(),
        };
        if let Some(id) = inst_opt {
            if self.ast.structinsts[id].failed {
                self.abandon();
            }
            return id;
        }
        for inst_id in self.ast.structs[st].insts.clone() {
            let inst_args = self.ast.structinsts[inst_id].args.clone();
            if self.type_args_eq(&inst_args, &args) {
                self.ast.set_type_struct_inst(t, inst_id);
                if self.ast.structinsts[inst_id].failed {
                    self.abandon();
                }
                return inst_id;
            }
        }
        self.limit_nested_insts(t);
        let inst_id = self.ast.new_struct_inst(st, args.clone());
        let is_root = self.ast.structs[st].is_root;
        if is_root {
            self.ast.structinsts[inst_id].sclass = SizeClass::Root;
            self.ast.structinsts[inst_id].flat = false;
        }
        self.ast.structs[st].insts.push(inst_id);
        self.ast.set_type_struct_inst(t, inst_id);
        let (generics, st_name, t_line) = (
            self.ast.structs[st].generics.clone(),
            self.ast.structs[st].name.clone(),
            self.ast.types[t].line,
        );
        let bindings = self.bind_generics(&generics, &args, "struct", &st_name, t_line);
        let mut ftypes = Vec::new();
        self.with_bindings(bindings, |tc| {
            for f in &tc.ast.structs[st].fields.clone() {
                ftypes.push(if f.is_pad {
                    None
                } else {
                    f.ty.map(|ty| tc.subst(ty))
                });
            }
        });
        self.ast.structinsts[inst_id].ftypes = ftypes;
        let fields = self.ast.structs[st].fields.clone();
        let lastreal = crate::ast::last_real_field(&fields);
        let (st_line, st_name) = (self.ast.structs[st].line, self.ast.structs[st].name.clone());
        self.typechain.push(t);
        self.begin_type_build();
        for (i, f) in fields.iter().enumerate() {
            if f.is_pad {
                continue;
            }
            let ft = self.ast.structinsts[inst_id].ftypes[i].unwrap();
            self.validate_type(ft, st_line, ValidPos::Field as i32);
            if let Some(zs) = self.zero_size_kind(ft) {
                let ts = self.type_str(ft);
                let at = if f.line.line > 0 { f.line } else { st_line };
                self.error_line(
                    at,
                    format!(
                        "field {} of struct {st_name} cannot be {zs}: {ts} (§3.4)",
                        f.name
                    ),
                );
            }
            let c = self.class_of(ft);
            if c == SizeClass::Resizable && !is_root {
                if i + 1 < fields.len() {
                    let pad_msg = if Some(i) == lastreal {
                        ", with no pad after it"
                    } else {
                        ""
                    };
                    self.error_line(st_line, format!("resizable field {} of struct {st_name} must be the final field{pad_msg}; use root struct for independently stored fields", f.name));
                }
                self.ast.structinsts[inst_id].sclass = SizeClass::Resizable;
            } else if c == SizeClass::Variable
                && self.ast.structinsts[inst_id].sclass == SizeClass::Fixed
            {
                self.ast.structinsts[inst_id].sclass = SizeClass::Variable;
            }
            self.ast.structinsts[inst_id].flat &= self.is_flat(ft);
        }
        if self.ast.structinsts[inst_id].sclass == SizeClass::Resizable {
            let mut fo = true;
            for (i, f) in fields.iter().enumerate() {
                if f.is_pad {
                    continue;
                }
                let ft = self.ast.structinsts[inst_id].ftypes[i].unwrap();
                if Some(i) == lastreal {
                    let is_arr = matches!(self.ast.types[ft].kind, TypeKind::Array { .. });
                    let is_st_fo = if let TypeKind::Struct { .. } = self.ast.types[ft].kind {
                        let inner_inst = self.get_struct_inst(ft);
                        self.ast.structinsts[inner_inst].frame_obj
                    } else {
                        false
                    };
                    fo &= is_arr || is_st_fo;
                } else {
                    fo &= self.class_of(ft) == SizeClass::Fixed && !self.has_rel_ref_t(ft, false);
                }
            }
            self.ast.structinsts[inst_id].frame_obj = fo;
        }
        self.ast.structinsts[inst_id].validated = true;
        self.typechain.pop();
        self.end_type_build();
        inst_id
    }

    pub fn get_enum_inst(&mut self, t: TypeId) -> EnumInstId {
        let (en, args, varmode, inst_opt) = match &self.ast.types[t].kind {
            TypeKind::Enum {
                en,
                args,
                varmode,
                inst,
            } => (*en, args.clone(), *varmode, *inst),
            _ => unreachable!(),
        };
        if let Some(id) = inst_opt {
            if self.ast.enuminsts[id].failed {
                self.abandon();
            }
            return id;
        }
        for inst_id in self.ast.enums[en].insts.clone() {
            let inst_args = self.ast.enuminsts[inst_id].args.clone();
            if self.type_args_eq(&inst_args, &args) {
                self.ast.set_type_enum_inst(t, inst_id);
                if self.ast.enuminsts[inst_id].failed {
                    self.abandon();
                }
                return inst_id;
            }
        }
        self.limit_nested_insts(t);
        let inst_id = self.ast.new_enum_inst(en, args.clone(), varmode);
        self.ast.enums[en].insts.push(inst_id);
        self.ast.set_type_enum_inst(t, inst_id);
        let (generics, en_name, en_line, t_line) = (
            self.ast.enums[en].generics.clone(),
            self.ast.enums[en].name.clone(),
            self.ast.enums[en].line,
            self.ast.types[t].line,
        );
        let bindings = self.bind_generics(&generics, &args, "enum", &en_name, t_line);
        let mut vftypes = Vec::new();
        self.with_bindings(bindings, |tc| {
            for v in &tc.ast.enums[en].variants.clone() {
                let mut fts = Vec::new();
                for f in &v.fields {
                    fts.push(if f.is_pad {
                        None
                    } else {
                        f.ty.map(|ty| tc.subst(ty))
                    });
                }
                vftypes.push(fts);
            }
        });
        self.ast.enuminsts[inst_id].vftypes = vftypes;
        let n_variants = self.ast.enums[en].variants.len();
        self.ast.enuminsts[inst_id].vbuilt = vec![0; n_variants];
        self.typechain.push(t);
        self.begin_type_build();
        for vi in 0..n_variants {
            self.build_variant(inst_id, vi);
        }
        self.ast.enuminsts[inst_id].validated = true;
        self.typechain.pop();
        self.end_type_build();
        if self.ast.enuminsts[inst_id].self_rel
            && self.ast.enuminsts[inst_id].var_class == SizeClass::Resizable
        {
            let resizable = |tc: &mut Self, vi: usize| -> bool {
                let fts: Vec<TypeId> = tc.ast.enuminsts[inst_id].vftypes[vi]
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                fts.into_iter()
                    .any(|ft| tc.class_of(ft) == SizeClass::Resizable)
            };
            let mut tail = 0;
            while tail < n_variants && !resizable(self, tail) {
                tail += 1;
            }
            for vi in 0..n_variants {
                let is_res = resizable(self, vi);
                let fts: Vec<TypeId> = self.ast.enuminsts[inst_id].vftypes[vi]
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                let has_rel = fts.into_iter().any(|ft| self.has_rel_ref_t(ft, false));
                if !is_res && has_rel {
                    let en_tid = self.ast.enum_of(en, args.clone(), false, en_line);
                    let ts = self.type_str(en_tid);
                    let (tail_name, vi_name) = (
                        self.ast.enums[en].variants[tail].name.clone(),
                        self.ast.enums[en].variants[vi].name.clone(),
                    );
                    self.error_line(en_line, format!("enum {ts} is resizable (its variant {tail_name}'s payload is), so a whole assignment may replace its variant (§4.4) and its payloads bind only by value (§8.1); the payload of its variant {vi_name} holds self-relative references, which a copy does not keep (§3.9): make them plain or `in pool` references"));
                }
            }
        }
        inst_id
    }

    pub fn build_variant(&mut self, inst_id: EnumInstId, vi: usize) {
        if self.ast.enuminsts[inst_id].vbuilt[vi] != 0 {
            return;
        }
        self.ast.enuminsts[inst_id].vbuilt[vi] = 1;
        let en = self.ast.enuminsts[inst_id].en;
        let (en_line, en_name, v_name) = (
            self.ast.enums[en].line,
            self.ast.enums[en].name.clone(),
            self.ast.enums[en].variants[vi].name.clone(),
        );
        let fields = self.ast.enums[en].variants[vi].fields.clone();
        let lastreal = crate::ast::last_real_field(&fields);
        for (i, f) in fields.iter().enumerate() {
            if f.is_pad {
                continue;
            }
            let ft = self.ast.enuminsts[inst_id].vftypes[vi][i].unwrap();
            self.validate_type(ft, en_line, ValidPos::Field as i32);
            if let Some(zs) = self.zero_size_kind(ft) {
                let ts = self.type_str(ft);
                let at = if f.line.line > 0 { f.line } else { en_line };
                // A type argument's: where the enum is instantiated.
                let from_arg = f
                    .ty
                    .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Generic { .. }));
                let at = match self.inst_site {
                    Some(site) if from_arg && site.line > 0 => site,
                    _ => at,
                };
                self.error_line(
                    at,
                    format!(
                        "field {} of variant {en_name}.{v_name} cannot be {zs}: {ts} (§3.4)",
                        f.name
                    ),
                );
            }
            let c = self.class_of(ft);
            if c == SizeClass::Resizable {
                if i + 1 < fields.len() {
                    let pad_msg = if Some(i) == lastreal {
                        ", with no pad after it"
                    } else {
                        ""
                    };
                    self.error_line(en_line, format!("resizable field {} of variant {en_name}.{v_name} must be the final field{pad_msg}", f.name));
                }
                self.ast.enuminsts[inst_id].var_class = SizeClass::Resizable;
            }
            if c != SizeClass::Fixed {
                self.ast.enuminsts[inst_id].all_fixed = false;
            }
            if self.has_rel_ref_t(ft, false) {
                self.ast.enuminsts[inst_id].self_rel = true;
            }
            self.ast.enuminsts[inst_id].flat &= self.is_flat(ft);
        }
        self.ast.enuminsts[inst_id].vbuilt[vi] = 2;
    }

    pub fn begin_type_build(&mut self) {
        self.typesbuilding += 1;
    }

    pub fn end_type_build(&mut self) {
        if self.typesbuilding == 1 {
            let mut i = 0;
            while i < self.laterpointees.len() {
                let LaterPointee { t, l, chain } = self.laterpointees[i].clone();
                let old_chain = std::mem::replace(&mut self.typechain, chain);
                self.validate_pointee(t, l);
                self.typechain = old_chain;
                i += 1;
            }
            self.laterpointees.clear();
        }
        self.typesbuilding -= 1;
    }

    pub fn with_default_scope<R, F: FnOnce(&mut Self) -> R>(
        &mut self,
        env: Option<FnSpecId>,
        callline: Line,
        f: F,
    ) -> R {
        let spec = self.cur_real_frame().spec;
        let mut fr = Frame::new();
        fr.spec = spec;
        fr.lexspec = env;
        fr.isfunval = true;
        fr.isdefault = true;
        fr.scopebase = self.scopes.len();
        fr.varbase = self.vars.len();
        fr.callline = callline;
        fr.bodyidx = self.outerbodies.len();
        self.frames.push(fr);
        let r = f(self);
        self.frames.pop();
        r
    }

    pub fn check_default_init(
        &mut self,
        n: &mut NodeId,
        ft: TypeId,
        owner: TypeId,
        sl: NodeId,
        field: &Field,
    ) -> Val {
        let field_name = field.name.clone();
        self.each_default_in_place(|tc, fr| {
            if let Some(df) = &fr.defaultfield
                && df.name == field_name {
                    let (dlit, downer) = (fr.defaultlit.unwrap_or(sl), fr.defaultowner.unwrap_or(owner));
                    let (prev_str, curr_str) = (tc.lit_type_str(dlit, downer), tc.lit_type_str(sl, owner));
                    let msg = format!("the default of field {field_name} of {prev_str} leads to this construction of {curr_str}, which takes it again (§3.2)");
                    // A variant literal starts at its enum name, not at the dot.
                    let start = match &tc.ast.nodes[sl].kind {
                        NodeKind::StructLit { ty, .. } => match tc.ast.types[*ty].kind {
                            TypeKind::Variant { adt, .. } => Some(tc.ast.types[adt].line),
                            _ => None,
                        },
                        _ => None,
                    };
                    let dot = tc.ast.nodes[sl].line;
                    match start {
                        Some(l) if l.file_idx == dot.file_idx && l.line == dot.line => {
                            tc.error_line(l, msg)
                        }
                        _ => tc.error(sl, msg),
                    }
                }
        });
        let t = match &self.ast.types[owner].kind {
            TypeKind::Variant { adt, .. } => *adt,
            _ => owner,
        };
        let sf = self.cur_real_frame().sf.unwrap_or(0);
        let env = self.ast.new_fun_val_env(sf);
        let n_line = self.ast.nodes[*n].line;
        let bindings = match &self.ast.types[t].kind {
            TypeKind::Struct { st, args, .. } => {
                let (st, args) = (*st, args.clone());
                self.bind_generics(
                    &self.ast.structs[st].generics.clone(),
                    &args,
                    "struct",
                    &self.ast.structs[st].name.clone(),
                    n_line,
                )
            }
            TypeKind::Enum { en, args, .. } => {
                let (en, args) = (*en, args.clone());
                self.bind_generics(
                    &self.ast.enums[en].generics.clone(),
                    &args,
                    "enum",
                    &self.ast.enums[en].name.clone(),
                    n_line,
                )
            }
            _ => Vec::new(),
        };
        self.ast.fnspecs[env].bindings = bindings;
        let field_clone = field.clone();
        self.with_default_scope(Some(env), Line::default(), |tc| {
            let fr = tc.frames.last_mut().unwrap();
            fr.defaultfield = Some(field_clone);
            fr.defaultlit = Some(sl);
            fr.defaultowner = Some(owner);
            tc.check_value(n, Some(ft), false, false, false)
        })
    }

    pub fn default_call(&mut self, t: TypeId, line: Line) -> Option<NodeId> {
        let callee = self.ast.new_node(
            NodeKind::Ident {
                name: "default".to_string(),
                ns: String::new(),
            },
            line,
        );
        let c = self.ast.new_node(
            NodeKind::Call {
                callee,
                tyargs: vec![t],
                args: Vec::new(),
                trailing: None,
            },
            line,
        );
        self.ast.nodes[c].implicit = true;
        Some(c)
    }

    /// An omitted optional field is `null` before this is asked (§4.2).
    pub fn default_value(&mut self, t: TypeId, line: Line) -> Option<NodeId> {
        if self.class_of(t) == SizeClass::Fixed {
            return self.default_call(t, line);
        }
        match &self.ast.types[t].kind {
            TypeKind::Array { .. } => Some(self.ast.new_node(
                NodeKind::ArrayLit {
                    elems: Vec::new(),
                    fill_val: None,
                    fill_count: None,
                    cap_expr: None,
                },
                line,
            )),
            TypeKind::PrimInt(_) => Some(self.ast.new_node(
                NodeKind::IntLit {
                    val: 0,
                    attr: String::new(),
                    is_uns: false,
                },
                line,
            )),
            _ => {
                let lt = if matches!(self.ast.types[t].kind, TypeKind::Enum { .. }) {
                    self.ast.variant_type_of(t, 0, line)
                } else {
                    t
                };
                let sl = self.ast.new_node(
                    NodeKind::StructLit {
                        ty: lt,
                        inits: Vec::new(),
                        default_all: true,
                    },
                    line,
                );
                self.ast.nodes[sl].implicit = true;
                Some(sl)
            }
        }
    }
}
