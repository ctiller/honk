use super::state::*;
use super::unused::prune_dead_locals;
use crate::ast::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage};

impl<'a> CodeGen<'a> {
    pub fn static_init_x(&mut self, n: NodeId, t: TypeId, out: &mut String) -> bool {
        if !self.is_fix(t) || self.has_rel_ref(t) {
            return false;
        }
        if let NodeKind::Ident { .. } = self.ast.nodes[n].kind
            && let Some(vdef) = self.ast.nodes[n].vdef
            && let Some(&init_n) = self.gstatic.get(&vdef)
        {
            let vt = self.ast.vardefs[vdef].ty;
            let ok = vt.is_some_and(|v| {
                self.t_eq(v, t)
                    || (matches!(self.ast.types[t].kind, TypeKind::PrimInt(_))
                        && matches!(self.ast.types[v].kind, TypeKind::PrimInt(_)))
            });
            return if ok {
                self.static_init_x(init_n, t, out)
            } else {
                false
            };
        }
        match self.ast.types[t].kind {
            TypeKind::PrimInt(storage) => {
                let NodeKind::IntLit { val, .. } = self.ast.nodes[n].kind else {
                    return false;
                };
                if storage == IntStorage::Varint {
                    return false;
                }
                *out = if val < 0 && storage == IntStorage::U64 {
                    format!("{}ULL", val as u64)
                } else {
                    Self::int_str(val)
                };
                true
            }
            TypeKind::PrimFloat { is_f32 } => {
                let NodeKind::FltLit { val, ref attr } = self.ast.nodes[n].kind else {
                    return false;
                };
                let val = if is_f32 { flt_at_f32(val, attr) } else { val };
                *out = Self::flt_str(val, is_f32);
                true
            }
            TypeKind::PrimBool => {
                let NodeKind::BoolLit(val) = self.ast.nodes[n].kind else {
                    return false;
                };
                *out = if val { "1" } else { "0" }.into();
                true
            }
            TypeKind::Struct { inst, st, .. } => {
                let Some(si) = inst else {
                    return false;
                };
                let inits = match &self.ast.nodes[n].kind {
                    NodeKind::StructLit { inits, .. } => inits.clone(),
                    _ => return false,
                };
                if self.ast.nodes[n].sinst != Some(si) {
                    return false;
                }
                let field_indices = self.ast.nodes[n].field_indices.clone();
                let (fields, ftypes) = (
                    self.ast.structs[st].fields.clone(),
                    self.ast.structinsts[si].ftypes.clone(),
                );
                let find_init = |fi: usize| -> Option<NodeId> {
                    field_indices
                        .iter()
                        .position(|&x| x == fi)
                        .and_then(|p| inits.get(p).map(|i| i.val))
                        .or_else(|| inits.get(fi).map(|i| i.val))
                };
                let mut parts = Vec::new();
                for (fi, field) in fields.iter().enumerate() {
                    if field.is_pad {
                        continue;
                    }
                    let Some(init_val) = find_init(fi) else {
                        return false;
                    };
                    let mut fx = String::new();
                    if !self.static_init_x(init_val, ftypes[fi].unwrap(), &mut fx) {
                        return false;
                    }
                    parts.push(format!(".{} = {fx}", Self::sanitize(&field.name)));
                }
                *out = if parts.is_empty() {
                    "{ 0 }".into()
                } else {
                    format!("{{ {} }}", parts.join(", "))
                };
                true
            }
            TypeKind::Array { akind, sub, .. } => {
                if akind != ArrayKind::Fixed {
                    return false;
                }
                let k = self.arr_size(t);
                if k < 1 {
                    return false;
                }
                match self.ast.nodes[n].kind.clone() {
                    NodeKind::StrLit { val, .. } => {
                        if k > MAXSTATICELEMS || !self.is_u8(sub) || val.len() as i64 != k {
                            return false;
                        }
                        let bytes: Vec<String> = val.iter().map(|b| format!("{b}")).collect();
                        *out = format!("{{ {{ {} }} }}", bytes.join(", "));
                        true
                    }
                    NodeKind::ArrayLit {
                        elems, fill_val, ..
                    } => {
                        let mut vals = Vec::new();
                        if let Some(fill) = fill_val {
                            if k > MAXSTATICELEMS {
                                return false;
                            }
                            let mut ex = String::new();
                            if !self.static_init_x(fill, sub, &mut ex) {
                                return false;
                            }
                            vals.resize(k as usize, ex);
                        } else {
                            if elems.len() as i64 != k {
                                return false;
                            }
                            for elem in elems {
                                let mut ex = String::new();
                                if !self.static_init_x(elem, sub, &mut ex) {
                                    return false;
                                }
                                vals.push(ex);
                            }
                        }
                        *out = format!("{{ {{ {} }} }}", vals.join(", "));
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    pub fn emit_global_decls(&mut self) {
        let globals = self.ast.globals.clone();
        for g in globals {
            let (defs, inits, ns) = match &self.ast.nodes[g].kind {
                NodeKind::VarDecl { inits, ns, .. } => {
                    (self.ast.nodes[g].defs.clone(), inits.clone(), ns.clone())
                }
                _ => continue,
            };
            for (di, &d) in defs.iter().enumerate() {
                let name = self.unique(Self::sanitize_ns(&ns, &self.ast.vardefs[d].name));
                if self.borrowed_pool_decl(d, &name) {
                    continue;
                }
                self.gnames.insert(d, format!("GS_GL->{name}"));
                let (d_ty, is_var) = (self.ast.vardefs[d].ty.unwrap(), self.ast.vardefs[d].is_var);
                if self.is_root(d_ty) {
                    let ct = self.ct(d_ty, true);
                    self.gblock.push_str(&format!("    {ct} {name};\n"));
                    for &c in &self.ast.vardefs[d].components.clone() {
                        let cf = self.ast.vardefs[c].component_field;
                        let cn = self.unique(format!("gs_component_{name}_{cf}"));
                        self.gnames.insert(c, format!("GS_GL->{cn}"));
                        let c_ty = self.ast.vardefs[c].ty.unwrap();
                        let fct = if self.is_resz(c_ty) && !self.is_frame_obj(c_ty) {
                            "gs_rhdr".into()
                        } else if self.is_bytes_t(c_ty) && !self.is_frame_obj(c_ty) {
                            "uint8_t *".into()
                        } else {
                            self.ct(c_ty, true)
                        };
                        self.gblock.push_str(&format!("    {fct} {cn};\n"));
                        if self.is_bytes_t(c_ty) {
                            let stk = self.unique(format!("gs_gstk_{cn}"));
                            self.gblock.push_str(&format!("    gs_stack {stk};\n"));
                            let sexpr = format!("(&GS_GL->{stk})");
                            self.gstks.insert(c, sexpr.clone());
                            self.gstkexprs.insert(sexpr);
                        }
                    }
                } else if self.is_resz(d_ty) {
                    self.emit_core_types();
                    let stk = self.unique(format!("gs_gstk_{name}"));
                    let rz_ct = self.rz_ct(d_ty);
                    self.gblock
                        .push_str(&format!("    {rz_ct} {name};\n    gs_stack {stk};\n"));
                    let sexpr = format!("(&GS_GL->{stk})");
                    self.gstks.insert(d, sexpr.clone());
                    self.gstkexprs.insert(sexpr);
                } else if self.is_bytes_t(d_ty) {
                    let stk = self.unique(format!("gs_gstk_{name}"));
                    self.gblock
                        .push_str(&format!("    uint8_t *{name};\n    gs_stack {stk};\n"));
                    let sexpr = format!("(&GS_GL->{stk})");
                    self.gstks.insert(d, sexpr.clone());
                    self.gstkexprs.insert(sexpr);
                } else {
                    let mut init = String::new();
                    let cq = self.ast.types[d_ty].cq;
                    if !is_var
                        && cq
                        && di < inits.len()
                        && self.static_init_x(inits[di], d_ty, &mut init)
                    {
                        let var_ct = self.var_ct(d);
                        self.data.push_str(&format!(
                            "static const GS_UNUSED {var_ct} {name} = {init};\n"
                        ));
                        self.gstatic.insert(d, inits[di]);
                        self.gnames.insert(d, format!("(*({var_ct} *)&{name})"));
                    } else if !is_var && cq && self.is_flat_fixed(d_ty) {
                        let var_ct = self.var_ct(d);
                        self.data
                            .push_str(&format!("static GS_UNUSED {var_ct} {name};\n"));
                        self.gshared.insert(d);
                        self.gnames.insert(d, name);
                    } else {
                        let var_ct = self.var_ct(d);
                        self.gblock.push_str(&format!("    {var_ct} {name};\n"));
                    }
                }
            }
        }
    }

    pub fn init_global_value(&mut self, d: VarDefId, init: NodeId) {
        let ty = self.ast.vardefs[d].ty.unwrap();
        if self.is_root(ty) {
            let si = self.ast.nodes[init]
                .sinst
                .expect("root struct init missing StructInst");
            let st = self.ast.structinsts[si].st;
            let field_indices = self.ast.nodes[init].field_indices.clone();
            let inits = match &self.ast.nodes[init].kind {
                NodeKind::StructLit { inits, .. } => inits.clone(),
                _ => Vec::new(),
            };
            for &c in &self.ast.vardefs[d].components.clone() {
                let i = self.ast.vardefs[c].component_field as usize;
                let init_val = field_indices
                    .iter()
                    .position(|&x| x == i)
                    .and_then(|p| inits.get(p).map(|f| f.val))
                    .or_else(|| inits.get(i).map(|f| f.val))
                    .unwrap_or(init);
                self.init_global_value(c, init_val);
                let (c_ty, ln) = (self.ast.vardefs[c].ty.unwrap(), self.ast.nodes[init].line);
                let ref_str = if matches!(self.ast.types[c_ty].kind, TypeKind::Ref { .. }) {
                    format!("&{}", self.var_loc(c).s)
                } else {
                    let cn = self.ast.vardefs[c].name.clone();
                    let id_n = self.ast.nodes.len();
                    self.ast.nodes.push(Node {
                        vdef: Some(c),
                        expr_type: Some(c_ty),
                        ..Node::new(
                            NodeKind::Ident {
                                name: cn,
                                ns: String::new(),
                            },
                            ln,
                        )
                    });
                    self.gen_ref_val(id_n, ln)
                };
                let fnm = Self::sanitize(&self.ast.structs[st].fields[i].name);
                let gn = self.gnames[&d].clone();
                self.l(format!("{gn}.{fnm} = {ref_str};"));
            }
        } else if self.is_resz(ty) {
            self.init_global_stack(d);
            let (stk, lenlv) = (self.gstks[&d].clone(), self.global_len_lv(d));
            self.gen_construct(init, &stk, Some(ty), &lenlv);
        } else if self.is_bytes_t(ty) {
            self.init_global_stack(d);
            let stk = self.gstks[&d].clone();
            self.gen_construct(init, &stk, Some(ty), "");
        } else if self.is_rel_ref(ty) {
            let (gn, gx, ln, rv) = (
                self.gnames[&d].clone(),
                self.gen_x(init),
                self.ast.nodes[init].line,
                self.rel_value(init),
            );
            self.emit_rel_store_at(&format!("(uint8_t *)&{gn}"), ty, &gx, ln, true, rv);
        } else {
            let gn = self.gnames[&d].clone();
            self.gen_any(init, Dst::lvalue(gn, Some(ty)));
        }
    }

    pub fn emit_global_init(&mut self) {
        self.curspec = None;
        self.reset_fn_state();
        self.spexpr = "0".into();
        self.push_sc(SC_FN);
        for g in self.ast.globals.clone() {
            let (defs, inits) = match &self.ast.nodes[g].kind {
                NodeKind::VarDecl { inits, .. } => (self.ast.nodes[g].defs.clone(), inits.clone()),
                _ => continue,
            };
            self.push_sc(SC_STMT);
            if defs.iter().any(|d| !self.gstatic.contains_key(d)) {
                self.l(format!("gs_eval_at = {g};"));
            }
            for (i, &d) in defs.iter().enumerate() {
                // (A borrowed pool's slot is bound by its region.)
                if !self.gstatic.contains_key(&d) && !self.gpoolrefs.contains_key(&d) {
                    self.init_global_value(d, inits[i]);
                }
            }
            if self.termjump
                && let Some(sc) = self.cscopes.last_mut()
            {
                sc.saves.clear();
            }
            self.pop_sc();
            self.termjump = false;
        }
        self.emit_exit_restores(0);
        self.cscopes.clear();
        let cur_max = self.stackown.get(&None).copied().unwrap_or(0);
        self.stackown.insert(None, cur_max.max(self.stkmax));
        let mut body = std::mem::take(&mut self.body);
        let decls = self.hoist_aggregate_decls(&mut body);
        self.body = body;
        let mut f = String::from("static void gs_init_globals(void *gs_a) {\n    (void)gs_a;\n");
        f.push_str(&prune_dead_locals(&format!("{decls}{}", self.body)));
        f.push_str("}\n\n");
        self.code.push_str(&f);
    }

    pub fn index_type_check(&mut self, x: &str, t: TypeId, ln: Line) -> String {
        let (arr_id, upto) = {
            let ix = self.ast.types[t].ix.as_ref().expect("expected TypeIndex");
            (ix.arr.expect("arr on TypeIndex"), ix.upto)
        };
        let n = self.global_len_lv(arr_id);
        let loc = self.loc_args(ln);
        if !upto {
            format!("GS_IDX({x}, {n}, {loc})")
        } else {
            format!(
                "((uint64_t)({x}) <= (uint64_t)({n}) ? ({x}) : (gs_idxfail((int64_t)({x}), ({n}), {loc}), (int64_t)0))"
            )
        }
    }

    pub fn global_len_lv(&mut self, d: VarDefId) -> String {
        let ty = self.ast.vardefs[d].ty.unwrap();
        let gn = self.gnames[&d].clone();
        self.rz_len_lv(ty, &gn)
    }

    pub fn init_global_stack(&mut self, d: VarDefId) {
        let stk = self.gstks[&d].clone();
        self.globalregions += 1;
        self.l(format!("gs_stack_init({stk});"));
        let (ty, gn) = (self.ast.vardefs[d].ty.unwrap(), self.gnames[&d].clone());
        if !self.is_resz(ty) || !self.is_frame_obj(ty) {
            let top = self.top(&stk);
            if self.is_resz(ty) {
                self.l(format!("{gn}.base = {top};\n{gn}.len = 0;"));
            } else {
                self.l(format!("{gn} = {top};"));
            }
        }
    }

    pub fn emit_program_init(&mut self) {
        self.data
            .push_str("static int gs_program_initialized;\nstatic int64_t gs_eval_at = -1;\n");
        self.bound_stacks();
        let roots = self.main_roots();
        let mainstacks = self.program_stacks(&roots);
        let mainsf = self.ast.main_function();
        let main_line = mainsf
            .map(|f| self.ast.functions[f].line)
            .unwrap_or_default();
        self.check_stack_limit("the main program", mainstacks, main_line);
        let mut workerregions = 0i64;
        for (name, sp) in self.worker_entries() {
            let stacks = self.program_stacks(&[sp]);
            let sf = self.ast.fnspecs[sp].sf;
            self.check_stack_limit(
                &format!("thread program {name}"),
                stacks,
                self.ast.functions[sf].line,
            );
            self.emit_thread_thunk(sp, stacks);
            let tr = self.thunkregions.get(&sp).copied().unwrap_or(0) as i64;
            workerregions = workerregions.max(stacks + tr);
        }
        let tot_stacks = mainstacks + self.globalregions as i64;
        let mut sym_cnt = 2usize;
        self.code.push_str("static void gs_program_init(int argc, char **argv);\n#if defined(GS_STACK_TRACE) && GS_STACK_TRACE\nstatic const gs_fn_sym GS_UNUSED gs_fn_syms[] = {\n    { (gs_fn_ptr)gs_init_globals, \"<init_globals>\", \"\", 0 },\n    { (gs_fn_ptr)gs_program_init, NULL, NULL, 0 },\n");
        let live_syms = self.livespecs.clone();
        for sp in live_syms {
            let sf = self.ast.fnspecs[sp].sf;
            let qn_str = Self::c_str(self.ast.functions[sf].qname.as_bytes());
            let ln = self.ast.functions[sf].line;
            let fl_ref = self.file_ref(ln);
            let ln_num = self.runtime_line(ln);
            let cname = self.sinfo[&sp].cname.clone();
            self.code.push_str(&format!(
                "    {{ (gs_fn_ptr){cname}, {qn_str}, {fl_ref}, {ln_num} }},\n"
            ));
            sym_cnt += 1;
            if self.program_budget(sp).is_some() {
                self.code.push_str(&format!(
                    "    {{ (gs_fn_ptr){cname}_stk, {qn_str}, {fl_ref}, {ln_num} }},\n"
                ));
                sym_cnt += 1;
            }
        }
        let er_syms = self.erqueue.clone();
        for sp in er_syms {
            if let Some(er_name) = self.ernames.get(&sp).cloned().filter(|s| !s.is_empty()) {
                let sf = self.ast.fnspecs[sp].sf;
                let qn_str = Self::c_str(self.ast.functions[sf].qname.as_bytes());
                let ln = self.ast.functions[sf].line;
                let fl_ref = self.file_ref(ln);
                let ln_num = self.runtime_line(ln);
                self.code.push_str(&format!(
                    "    {{ (gs_fn_ptr){er_name}, {qn_str}, {fl_ref}, {ln_num} }},\n"
                ));
                sym_cnt += 1;
            }
        }
        self.code.push_str(&format!(
            "}};\n#define GS_FN_SYMS_PTR gs_fn_syms\n#define GS_FN_SYMS_CNT {sym_cnt}\n#else\n#define GS_FN_SYMS_PTR NULL\n#define GS_FN_SYMS_CNT 0\n#endif\n"
        ));
        let cov_init = self.coverage_init();
        self.code.push_str(&format!(
            "static void gs_program_init(int argc, char **argv) {{\n    if (gs_program_initialized) return;\n{cov_init}    gs_rt_init(argc, argv, {mainstacks}, {tot_stacks}, {workerregions});\n"
        ));
        let dllibs = self.dl_libs();
        let dl_cnt = self
            .usedexterns
            .iter()
            .filter(|&&sp| !self.ast.functions[self.ast.fnspecs[sp].sf].dylib.is_empty())
            .count();
        self.dlbinds += dl_cnt;
        if !dllibs.is_empty() {
            self.code.push_str(&format!(
                "    gs_dl_bind(gs_dllibs, {}, gs_dlbinds, {});\n",
                dllibs.len(),
                self.dlbinds
            ));
        }
        let mut qnames: Vec<String> = self.queues.values().cloned().collect();
        qnames.sort();
        for q in &qnames {
            self.code.push_str(&format!("    gs_qinit(&{q});\n"));
        }
        let tail = Self::program_init_tail();
        self.code.push_str(&tail);
        if self.library {
            let mc = self.main_call();
            self.code.push_str(&format!("void honk_init(int argc, char **argv) {{\n    if (gs_program_initialized) return;\n    gs_program_init(argc, argv);\n{mc}}}\n\nvoid honk_exit(void) {{\n    if (!gs_program_initialized) return;\n    gs_rt_stop();\n    free(gs_stks);\n    gs_stks = NULL;\n    gs_nstks = 0;\n"));
            for q in &qnames {
                self.code.push_str(&format!("    gs_qfree(&{q});\n"));
            }
            self.code.push_str("    gs_program_initialized = 0;\n}\n\n");
        }
    }

    pub fn main_call(&mut self) -> String {
        if let Some(sf) = self.ast.main_function()
            && let Some(&sp) = self.ast.functions[sf].specs.first()
            && let Some(mi) = self.sinfo.get(&sp)
        {
            let sp_arg = if mi.needssp { "0" } else { "" };
            format!("    {}({sp_arg});\n", mi.cname)
        } else {
            String::new()
        }
    }

    pub fn emit_exports(&mut self) {
        for sf in self.ast.functions.clone() {
            if !sf.is_export {
                continue;
            }
            let sp = sf.specs[0];
            let (si, spec) = (self.sinfo[&sp].clone(), &self.ast.fnspecs[sp]);
            let (arg_types, rets) = (spec.arg_types.clone(), spec.rets.clone());
            let rslice =
                !rets.is_empty() && matches!(self.ast.types[rets[0]].kind, TypeKind::Slice { .. });
            let mut params = Vec::new();
            let mut argv = Vec::new();
            for (i, &at) in arg_types.iter().enumerate() {
                let arg = self.unique(format!("gs_export_arg{i}"));
                params.push(format!("{} {arg}", self.ct(at, true)));
                self.push_arg(&mut argv, at, &arg);
            }
            let outlen = self.unique("gs_export_len");
            if rslice {
                params.push(format!("gs_i64 *{outlen}"));
            }
            let pstr = if params.is_empty() {
                "void".into()
            } else {
                params.join(", ")
            };
            let mut astr = argv.join(", ");
            if !astr.is_empty() && si.needssp {
                astr.push_str(", ");
            }
            if si.needssp {
                astr.push('0');
            }
            let ret = if rets.is_empty() {
                "void".into()
            } else if rslice {
                "const uint8_t *".into()
            } else {
                self.ct(rets[0], true)
            };
            self.exportprotos
                .push_str(&format!("{ret} {}({pstr});\n", sf.cname));
            self.code.push_str(&format!("{ret} {}({pstr}) {{\n    if (!gs_program_initialized)\n        gs_panic(\"honk_init must be called before exported functions\");\n", sf.cname));
            if rslice {
                let val = self.unique("gs_export_result");
                let rct = self.ct(rets[0], true);
                self.code.push_str(&format!("    if (!{outlen}) gs_panic(\"exported slice length pointer is null\");\n    {rct} {val} = {}({astr});\n    *{outlen} = {val}.len;\n    return (const uint8_t *){val}.data;\n", si.cname));
            } else if rets.is_empty() {
                self.code.push_str(&format!("    {}({astr});\n", si.cname));
            } else {
                self.code
                    .push_str(&format!("    return {}({astr});\n", si.cname));
            }
            self.code.push_str("}\n\n");
        }
    }

    pub fn emit_main(&mut self) {
        self.emit_eval_entry();
        let mc = self.main_call();
        let status = self
            .ast
            .main_function()
            .is_some_and(|sf| self.ast.functions[sf].has_rets);
        let (mc, ret) = if status && !mc.is_empty() {
            (
                format!("    gs_i64 gs_main_status = {}", mc.trim_start()),
                "(int)gs_main_status",
            )
        } else {
            (mc, "0")
        };
        self.code.push_str(&format!("int main(int argc, char **argv) {{\n    gs_program_init(argc, argv);\n{mc}    gs_rt_stats();\n    return {ret};\n}}\n"));
    }

    pub fn emit_extern_call(&mut self, c: NodeId, sp: FnSpecId) -> Vec<String> {
        if !self.usedexterns.contains(&sp) {
            self.usedexterns.push(sp);
        }
        let sf = self.ast.fnspecs[sp].sf;
        let ats = self.ast.fnspecs[sp].arg_types.clone();
        let rets_sp = self.ast.fnspecs[sp].rets.clone();
        let f_dylib = self.ast.functions[sf].dylib.clone();
        let f_cname = self.ast.functions[sf].cname.clone();
        let f_takes_loc = self.ast.functions[sf].takes_loc;
        let mut grows = self.ast.functions[sf].reads_all_tops;
        let callee = if f_dylib.is_empty() {
            f_cname
        } else {
            self.dl_call(sp)
        };
        let an = self.call_arg_nodes(c, ats.len());
        let mut args = Vec::with_capacity(ats.len() + 1);
        for (i, &pt) in ats.iter().enumerate() {
            let is_ref = matches!(self.ast.types[pt].kind, TypeKind::Ref { .. });
            let x = if is_ref {
                self.gen_x(an[i])
            } else {
                self.gen_xd(an[i], pt)
            };
            if self.holds_fat_ref(pt) {
                grows = true;
            }
            args.push(self.snapshot(pt, &x));
        }
        if f_takes_loc {
            args.push(self.caller_loc(self.ast.nodes[c].line));
        }
        if grows {
            self.mark_flush("*");
        }
        let argstr = args.join(", ");
        let mut ret = Vec::new();
        if let Some(&r0_t) = rets_sp.first() {
            let (r0, ct) = (self.t(), self.ct(r0_t, true));
            self.l(format!("{ct} {r0} = {callee}({argstr});"));
            ret.push(r0);
        } else {
            self.l(format!("{callee}({argstr});"));
        }
        if grows {
            self.mark_reload("*");
        }
        ret
    }
    // Function values use the C ABI; only pointees need packed alignment.
    pub fn extern_proto(&mut self, sp: FnSpecId) -> String {
        let sf = self.ast.fnspecs[sp].sf;
        let dylib = !self.ast.functions[sf].dylib.is_empty();
        let cname = self.ast.functions[sf].cname.clone();
        let rets = self.ast.fnspecs[sp].rets.clone();
        let arg_types = self.ast.fnspecs[sp].arg_types.clone();
        let ret = if rets.is_empty() {
            "void".into()
        } else {
            self.ct(rets[0], false)
        };
        let name = if dylib {
            format!("(*{})", self.dl_slot(sp))
        } else {
            cname
        };
        let mut s_types = Vec::new();
        let mut p = Vec::new();
        for (i, &t) in arg_types.iter().enumerate() {
            let ct = self.ct(t, false);
            p.push(format!("{ct} a{i}"));
            s_types.push(ct);
        }
        let slist = if s_types.is_empty() {
            "void".into()
        } else {
            s_types.join(", ")
        };
        let plist = if p.is_empty() {
            "void".into()
        } else {
            p.join(", ")
        };
        let st = if dylib { "static " } else { "" };
        let mut s = format!("{st}{ret} {name}({slist});\n");
        if dylib {
            let alist: Vec<_> = (0..p.len()).map(|i| format!("a{i}")).collect();
            let (slot, call) = (self.dl_slot(sp), self.dl_call(sp));
            let rkw = if rets.is_empty() { "" } else { "return " };
            let args = alist.join(", ");
            s += &format!("static GS_DL_CALL {ret} {call}({plist}) {{ {rkw}{slot}({args}); }}\n");
        }
        s
    }

    pub fn gen_blocked<F: FnMut(&mut Self)>(
        &mut self,
        f: NodeId,
        k: i32,
        more: &str,
        step: &str,
        bind: &mut F,
        cond: &str,
    ) {
        let nf = &self.ast.nodes[f];
        let NodeKind::ForLoop { body, .. } = nf.kind else {
            unreachable!()
        };
        let binders: Vec<VarDefId> = [nf.vdef, nf.idx_def].into_iter().flatten().collect();
        let (strip_k, lane_mods) = (nf.strip_k, nf.lane_mods.clone());
        let lp = self.open_loop(body, None, &binders, &Dst::discard());
        let si = lp.si as usize;
        self.cscopes[si].straight = self.straight_code(Some(body));
        self.with_name_scope(|cg| {
            let tag = ["sum terms in blocks of", "strip-mined by"][(strip_k != 0) as usize];
            cg.l(format!("/* loop shape: {tag} {k} */"));
            cg.l(format!("while ({more}) {{"));
            cg.ind += 1;
            let l = cg.t();
            let inner = format!("for (int64_t {l} = 0; {l} < {k}; {l}++, {step}) {{");
            if strip_k != 0 {
                cg.l(inner);
                cg.ind += 1;
                bind(cg);
                for &m in &lane_mods {
                    let ty = cg.ct(cg.ast.nodes[m].expr_type.unwrap(), true);
                    cg.substs.insert(m, format!("(({ty}){l})"));
                }
                cg.gen_body_copy(body, si as i32, 0);
                for m in &lane_mods {
                    cg.substs.remove(m);
                }
                cg.ind -= 1;
                cg.l("}");
            } else {
                let NodeKind::Block { stmts, tail, .. } = &cg.ast.nodes[body].kind else {
                    unreachable!()
                };
                let an = stmts.first().copied().or(*tail).unwrap();
                let (lhs, rhs) = match cg.ast.nodes[an].kind {
                    NodeKind::Assign { lhs, rhs, .. } => (lhs, rhs),
                    _ => unreachable!(),
                };
                let (sum, terms) = (cg.gen_loc(lhs), cg.t());
                let cty = cg.ct(sum.t.unwrap(), true);
                cg.l(format!("{cty} {terms}[{k}];"));
                cg.l(inner);
                cg.ind += 1;
                bind(cg);
                cg.push_sc(SC_STMT);
                cg.termjump = false;
                let r = cg.gen_x(rhs);
                cg.l(format!("{terms}[{l}] = {r};"));
                cg.pop_sc();
                cg.termjump = false;
                let s = cg.cscopes[si].clone();
                cg.emit_restores(&s);
                cg.ind -= 1;
                cg.l("}");
                let l2 = cg.t();
                cg.l(format!(
                    "for (int64_t {l2} = 0; {l2} < {k}; {l2}++) {} = {} + {terms}[{l2}];",
                    sum.s, sum.s
                ));
            }
            cg.ind -= 1;
            cg.l("}");
        });
        let lbl = self.lbl();
        let sc = &mut self.cscopes[si];
        (sc.usedcnt, sc.cntlbl) = (false, lbl);
        sc.saves.clear();
        sc.defers.clear();
        self.l(format!("for (; {cond}; {step}) {{"));
        self.ind += 1;
        bind(self);
        self.gen_body_copy(body, si as i32, 0);
        self.ind -= 1;
        self.l("}");
        self.close_loop(&lp);
    }
}
