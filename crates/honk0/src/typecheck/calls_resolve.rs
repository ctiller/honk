use super::state::*;
use crate::ast::*;
use crate::builtins::{BF_MEMBER, BF_PROPERTY, lookup_builtin};
use crate::clone::clone_node;

/// The builtin a call's name may mean: the global namespace's, written
/// `f`, `::f` or `std::f` (§11.1).
fn global_leaf(name: &str) -> &str {
    let n = name.strip_prefix("::").unwrap_or(name);
    match n.strip_prefix("std::") {
        Some(leaf) if !leaf.contains("::") => leaf,
        _ => n,
    }
}

fn add_outer_fn(tc: &mut TypeCheck<'_>, found: &mut Vec<OuterFn>, o: OuterFn) {
    for f in found.iter() {
        if tc.ast.functions[f.sf].params.len() != tc.ast.functions[o.sf].params.len() {
            continue;
        }
        let mut same = true;
        for i in 0..tc.ast.functions[f.sf].params.len() {
            let (a, b) = (
                tc.ast.functions[f.sf].params[i].ty,
                tc.ast.functions[o.sf].params[i].ty,
            );
            same = match (a, b) {
                (Some(ta), Some(tb)) => tc.type_eq(ta, tb),
                (None, None) => true,
                _ => false,
            };
            if !same {
                break;
            }
        }
        if same {
            return;
        }
    }
    found.push(o);
}

impl<'a> TypeCheck<'a> {
    pub fn arg_nodes(&self, c: NodeId) -> Vec<NodeId> {
        let mut an = Vec::new();
        let callee = match &self.ast.nodes[c].kind {
            NodeKind::Call { callee, .. } => *callee,
            _ => return an,
        };
        if let NodeKind::Dot { obj, .. } = &self.ast.nodes[callee].kind {
            an.push(*obj);
        }
        if let NodeKind::Call { args, .. } = &self.ast.nodes[c].kind {
            an.extend(args);
        }
        an
    }

    pub fn set_arg_node(&mut self, c: NodeId, mut i: usize, n: NodeId) {
        let callee = match &self.ast.nodes[c].kind {
            NodeKind::Call { callee, .. } => *callee,
            _ => return,
        };
        if let NodeKind::Dot { obj, .. } = &mut self.ast.nodes[callee].kind {
            if i == 0 {
                *obj = n;
                return;
            }
            i -= 1;
        }
        if let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind
            && i < args.len()
        {
            args[i] = n;
        }
    }

    pub fn set_arg_nodes(&mut self, c: NodeId, an: &[NodeId]) {
        for (i, &n) in an.iter().enumerate() {
            self.set_arg_node(c, i, n);
        }
    }

    pub fn check_call(&mut self, c: NodeId, expected: Option<TypeId>) -> Val {
        let (first_def, n_def) = if let Some(ci) = &mut self.ast.nodes[c].call_info {
            ci.spec = None;
            ci.dispatch.clear();
            ci.builtin = -1;
            ci.ret_types.clear();
            ci.fmt_specs.clear();
            ci.fmt_contexts.clear();
            let (fd, nd) = (ci.first_default, ci.n_defaults);
            ci.first_default = 0;
            ci.n_defaults = 0;
            (fd, nd)
        } else {
            self.ast.nodes[c].call_info = Some(Box::new(CallInfo {
                builtin: -1,
                ..Default::default()
            }));
            (0, 0)
        };
        self.contextualfloats.remove(&c);
        self.lastcallrets.clear();
        if n_def > 0
            && let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind
            && first_def + n_def <= args.len()
        {
            args.drain(first_def..first_def + n_def);
        }
        let (callee, implicit, tyargs_list, trailing_fv) = match &self.ast.nodes[c].kind {
            NodeKind::Call {
                callee,
                tyargs,
                trailing,
                ..
            } => (
                *callee,
                self.ast.nodes[c].implicit,
                tyargs.clone(),
                *trailing,
            ),
            _ => unreachable!(),
        };
        // An all-literal region adapts to its numeric destination (§6.4).
        self.region_want = match &self.ast.nodes[callee].kind {
            NodeKind::Ident { name, .. } if self.ast.surface.lit_regions.contains(name) => expected
                .filter(|&t| {
                    matches!(
                        self.ast.types[t].kind,
                        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }
                    )
                }),
            _ => None,
        };
        if !implicit {
            for t in tyargs_list {
                self.const_names_in(t);
            }
        }
        if let Some(fv) = trailing_fv
            && let NodeKind::FunVal { params, .. } = &self.ast.nodes[fv].kind
        {
            let params = params.clone();
            self.signature_names(&params, &[], &[]);
            for p in &params {
                if let Some(pty) = p.ty {
                    self.const_names_in(pty);
                }
            }
        }

        let saved_results = std::mem::replace(
            &mut self.callresultdsts,
            if Some(c) == self.multidestnode {
                self.multidests.clone()
            } else {
                vec![self.curdst.clone()]
            },
        );
        let saved_resulttype = std::mem::replace(&mut self.callresulttype, expected);
        let saved_forward =
            std::mem::replace(&mut self.callforwarding, Some(c) == self.multidestnode);
        let saved_curdst = std::mem::take(&mut self.curdst);
        let saved_constslot = std::mem::replace(&mut self.constslot, false);

        let res = match self.ast.nodes[callee].kind {
            NodeKind::Dot { .. } => self.check_ufcs_call(c, callee, expected),
            NodeKind::Ident { .. } => self.check_named_call(c, callee, expected),
            _ => self.error(c, "this expression cannot be called"),
        };
        self.callresultdsts = saved_results;
        self.callresulttype = saved_resulttype;
        self.callforwarding = saved_forward;
        self.curdst = saved_curdst;
        self.constslot = saved_constslot;
        res
    }

    /// The main program's `args` parameter (bound as its first local) is
    /// the program's own, and hides no function of its name.
    fn is_program_param(&self, vd: VarDefId) -> bool {
        let v = &self.ast.vardefs[vd];
        v.name == "args"
            && v.owner_spec.is_some_and(|s| {
                self.ast
                    .surface
                    .programs
                    .contains_key(&self.ast.fnspecs[s].sf)
            })
    }

    pub fn check_named_call(&mut self, c: NodeId, id: NodeId, expected: Option<TypeId>) -> Val {
        let (name, ns, exp_err) = match &self.ast.nodes[id].kind {
            NodeKind::Ident { name, ns } => (
                name.clone(),
                ns.clone(),
                self.ast.nodes[id].expansion_error.clone(),
            ),
            _ => unreachable!(),
        };
        if !exp_err.is_empty() {
            self.error(id, exp_err);
        }
        self.local_qualifier(&name, id);
        // A call looks up its name as any use does (§11.1).
        if let Some(vd) = self.lookup_var(&name, &ns, None)
            && !self.is_program_param(vd)
        {
            self.error(c, format!("{name} is a variable, not a function"));
        }
        let mut fb = None;
        if let Some(t) = self.lookup_type_param(&name, &mut fb) {
            let ts = self.type_str(t);
            self.error(
                c,
                format!("type parameter {name} is bound to the type {ts}, not a function"),
            );
        }
        if let Some(fb) = fb {
            self.ast.nodes[id].vdef = None;
            return self.check_fun_val_call(c, &fb, expected);
        }
        let mut env = None;
        let mut cands = self.lookup_local_fns(&name, &mut env);
        let bare = self.ast.surface.bare_ops.get(&id).cloned();
        let mut envs = Vec::new();
        if let Some(names) = &bare {
            (cands, envs) = self.bare_op_candidates(id, names);
        }
        // The built-in functions are the global namespace's, and join its
        // set of their name (§11.1).
        let mut global_set = false;
        if cands.is_empty() {
            self.default_scope_name(&name, c, false);
            let std = self.std_here();
            cands = self.ast.lookup_functions_in(&name, &ns, std).to_vec();
            match self.ast.lookup_kind(&name, &ns, std) {
                Some((NsKind::Fns, t)) => global_set = self.ast.is_global_table(t),
                Some((k, _)) if cands.is_empty() => {
                    self.error(c, format!("{name} is a {}, not a function", k.what()));
                }
                _ => {}
            }
        }
        if bare.is_none() {
            envs = vec![env; cands.len()];
        }
        // Callable array members use the same receiver-first arguments in free
        // and method syntax (§7.1, §12); properties remain non-callable.
        let bd = lookup_builtin(global_leaf(&name));
        if !cands.is_empty() {
            let mut nopre: Option<NodeId> = None;
            let entryreach = self.reachable;
            let mut nomatch = false;
            let has_nomatch = bd.is_some() && global_set;
            let v = self.resolve_call(
                c,
                (&cands, &envs),
                &name,
                (None, &mut nopre),
                (
                    entryreach,
                    if has_nomatch {
                        Some(&mut nomatch)
                    } else {
                        None
                    },
                ),
                expected,
            );
            if !nomatch {
                if bare.is_some()
                    && let Some(sp) = self.ast.nodes[c].call_info.as_ref().and_then(|i| i.spec)
                {
                    let chosen = self.ast.functions[self.ast.fnspecs[sp].sf].name.clone();
                    self.ast.nodes[id].kind = NodeKind::Ident {
                        name: chosen,
                        ns: String::new(),
                    };
                }
                return v;
            }
            let mut fallback = self.builtinfallback.clone();
            if let NodeKind::Call { args, .. } = &self.ast.nodes[c].kind {
                fallback.extend(args);
            }
            let saved_fallback = std::mem::replace(&mut self.builtinfallback, fallback);
            self.reachable = entryreach;
            let mut c_args = match &self.ast.nodes[c].kind {
                NodeKind::Call { args, .. } => args.clone(),
                _ => Vec::new(),
            };
            let ret = self.check_builtin(c, bd.unwrap(), &mut c_args, None);
            if let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind {
                *args = c_args;
            }
            self.builtinfallback = saved_fallback;
            return ret;
        }
        let Some(bd) = bd else {
            if self
                .lookup_var(&name, &ns, None)
                .is_some_and(|vd| !self.is_program_param(vd))
            {
                self.error(c, format!("{name} is a variable, not a function"));
            }
            self.error(c, format!("unknown function: {name}"));
        };
        if (bd.flags & BF_PROPERTY) != 0 {
            self.error(
                c,
                format!("{name} is a property (use a.{name}), not a call"),
            );
        }
        let mut c_args = match &self.ast.nodes[c].kind {
            NodeKind::Call { args, .. } => args.clone(),
            _ => Vec::new(),
        };
        let ret = self.check_builtin(c, bd, &mut c_args, None);
        if let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind {
            *args = c_args;
        }
        ret
    }

    /// Match installations after generic substitution; the innermost of each
    /// identical instantiation shadows its outer installations.
    fn bare_op_candidates(
        &mut self,
        callee: NodeId,
        candidates: &[crate::ast::surface::CapabilityOp],
    ) -> (Vec<FnId>, Vec<Option<FnSpecId>>) {
        let required = self.ast.nodes[callee].cap_type.map(|t| {
            let (TypeKind::Generic { args, .. } | TypeKind::Unresolved { args, .. }) =
                self.ast.types[t].kind.clone()
            else {
                unreachable!()
            };
            args.into_iter().map(|t| self.subst(t)).collect::<Vec<_>>()
        });
        let mut seen: Vec<Vec<TypeId>> = Vec::new();
        let (mut out, mut envs) = (Vec::new(), Vec::new());
        let mut unbounded = None;
        for candidate in candidates {
            let mut e = None;
            let fs = self.lookup_local_fns(&candidate.name, &mut e);
            if fs.is_empty() {
                continue;
            }
            let args: Vec<TypeId> = candidate
                .args
                .iter()
                .map(|&t| self.subst_env(t, e))
                .collect();
            if required
                .as_ref()
                .is_some_and(|r| !self.type_args_eq(r, &args))
                || seen.iter().any(|s| self.type_args_eq(s, &args))
            {
                continue;
            }
            if !self.row_admits(fs[0], &candidate.effect, &args) {
                unbounded.get_or_insert((candidate.effect.clone(), args));
                continue;
            }
            envs.extend(std::iter::repeat_n(e, fs.len()));
            seen.push(args);
            out.extend(fs);
        }
        if out.is_empty()
            && let Some((effect, args)) = unbounded
        {
            let leaf = crate::ast::split_name(&effect, "").0;
            let shown = format!(
                "{leaf}<{}>",
                args.iter()
                    .map(|&t| self.type_str(t))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let written = match &self.ast.nodes[callee].kind {
                NodeKind::Ident { name, .. } => self
                    .ast
                    .surface
                    .written_callee
                    .get(&callee)
                    .unwrap_or(name)
                    .clone(),
                _ => String::new(),
            };
            let op = crate::ast::split_name(&written, "").0;
            let what = if required.is_some() {
                format!("{shown}::{op}")
            } else {
                written.clone()
            };
            self.error(
                callee,
                format!("unhandled capability {shown} in call to {what} (effects §3.1)"),
            );
        }
        if out.is_empty() && required.is_some() {
            self.error(callee, "no matching capability instantiation in scope");
        }
        (out, envs)
    }

    /// Whether the written rows an operation `op` crosses on its way out
    /// of the function here name its capability `effect<args>` (effects
    /// §3.1: a written row bounds its function). A row that names `effect`
    /// only at other arguments does not; one that does not name it at all
    /// is judged by name before typechecking.
    fn row_admits(&mut self, op: FnId, effect: &str, args: &[TypeId]) -> bool {
        let mut at = self.cur_real_frame().sf;
        while let Some(g) = at {
            let mut o = self.ast.functions[op].outer;
            while let Some(h) = o {
                if h == g {
                    return true;
                }
                o = self.ast.functions[h].outer;
            }
            let mut original = g;
            while let Some(f) = self.ast.functions[original].handled_original {
                original = f;
            }
            let named: Vec<Vec<TypeId>> = (self.ast.surface.written_rows.get(&original))
                .into_iter()
                .flatten()
                .filter(|(e, _)| e == effect)
                .map(|(_, a)| a.clone())
                .collect();
            if !named.is_empty() {
                let mut admitted = false;
                for row in named {
                    let row: Vec<TypeId> = row.into_iter().map(|t| self.subst(t)).collect();
                    admitted |= self.type_args_eq(&row, args);
                }
                if !admitted {
                    return false;
                }
            }
            at = self.ast.functions[g].outer;
        }
        true
    }

    pub fn lookup_local_fns(&mut self, name: &str, env: &mut Option<FnSpecId>) -> Vec<FnId> {
        if !self.declsite_fn_names.contains(name) {
            return Vec::new();
        }
        let mut found: Vec<OuterFn> = Vec::new();
        let top = self.frames.len() - 1;
        let mut local = false;
        let scopebase = self.frames[top].scopebase;
        if let Some(entries) = self.nested_by_name.get(name).cloned()
            && let Some(&(si, _, _)) = entries.last()
            && si >= scopebase
        {
            *env = self.frames[top].lexspec;
            local = true;
            for &(sj, j, sfj) in entries.iter().rev() {
                if sj < si {
                    break;
                }
                if sj == si {
                    add_outer_fn(
                        self,
                        &mut found,
                        OuterFn {
                            sf: sfj,
                            env: *env,
                            scopeserial: 0,
                            order: j,
                        },
                    );
                }
            }
        }
        if !local {
            if let Some(decl_idx) = self.frames[top].decl {
                let len = self.declsites[decl_idx]
                    .fn_by_name
                    .get(name)
                    .map_or(0, |c| c.len());
                if len > 0 {
                    let first_o = self.declsites[decl_idx].fn_by_name[name][0];
                    let serial = first_o.scopeserial;
                    *env = first_o.env;
                    if len == 1 {
                        found.push(first_o);
                    } else {
                        let candidates = self.declsites[decl_idx].fn_by_name[name].clone();
                        for o in candidates {
                            if o.scopeserial == serial {
                                add_outer_fn(self, &mut found, o);
                            }
                        }
                    }
                }
            } else {
                let (mut serial, mut first, mut target_env) = (0, true, None);
                let name_owned = name.to_string();
                self.for_outer_fns(top, |tc, o| {
                    if tc.ast.functions[o.sf].name != name_owned {
                        return false;
                    }
                    if first {
                        serial = o.scopeserial;
                        target_env = o.env;
                        first = false;
                    } else if o.scopeserial != serial {
                        return false;
                    }
                    add_outer_fn(tc, &mut found, o);
                    false
                });
                if !first {
                    *env = target_env;
                }
            }
        }
        found.sort_by_key(|a| a.order);
        found.into_iter().map(|f| f.sf).collect()
    }

    pub fn local_fn_value(&mut self, fns: &[FnId], env: Option<FnSpecId>) -> FnValBind {
        let set = if fns.len() > 1 {
            self.localfnsets.insert(fns.to_vec());
            fns.to_vec()
        } else {
            Vec::new()
        };
        FnValBind {
            named: Some(fns[0]),
            env,
            set,
            ..Default::default()
        }
    }

    pub fn check_ufcs_call(&mut self, c: NodeId, d: NodeId, expected: Option<TypeId>) -> Val {
        if self.ast.nodes[d].accessor_owner.is_some() {
            self.error(d, "const for field accessor is not callable");
        }
        let (d_obj, d_name, d_ns) = match &self.ast.nodes[d].kind {
            NodeKind::Dot { obj, name, ns, .. } => (*obj, name.clone(), ns.clone()),
            _ => unreachable!(),
        };
        let entryreach = self.reachable;
        let saved_argpath = self.argpath;
        self.argpath = Some(d_obj);
        let mut ov = self.check_v(d_obj, None);
        self.argpath = saved_argpath;
        self.ast.nodes[d_obj].expr_type = ov.ty;
        let mut rt = ov.ty.expect("receiver must have a type");
        let optional = self.is_optional(rt);
        if let TypeKind::Ref { sub, .. } = self.ast.types[rt].kind {
            rt = sub;
        }

        let bd = lookup_builtin(&d_name);
        if let Some(bd) = bd
            && (bd.flags & BF_MEMBER) != 0
            && (bd.flags & BF_PROPERTY) == 0
            && matches!(self.ast.types[rt].kind, TypeKind::Array { .. })
        {
            if optional {
                self.error(
                    c,
                    "optional value must be narrowed (if/guard/assert) before use",
                );
            }
            if let Some(ic) = ov.implicitcopy {
                self.implicit_copy_error(ic);
            }
            self.ref_copy_warnings(&ov);
            let mut argnodes = self.arg_nodes(c);
            self.ast.nodes[d].member = bd.kind as i32;
            let v = self.check_builtin(c, bd, &mut argnodes, Some(&mut ov));
            self.set_arg_nodes(c, &argnodes);
            return v;
        }
        if let TypeKind::Struct { st, .. } = self.ast.types[rt].kind {
            for f in &self.ast.structs[st].fields {
                if !f.is_pad && f.name == d_name {
                    self.error(c, format!("field {d_name} is not callable"));
                }
            }
        }
        // The functions of its name in the namespace of the receiver's type
        // come first, ahead of every local scope, and every declaration of
        // it that is not a function is skipped (§7.1).
        let std = self.std_here();
        let mut env = None;
        let mut cands = self.ast.receiver_methods(&d_name, rt, std).to_vec();
        if cands.is_empty() {
            cands = self.lookup_local_fns(&d_name, &mut env);
            if cands.is_empty() {
                self.default_scope_name(&d_name, c, true);
                cands = self.ast.lookup_only_functions(&d_name, &d_ns, std).to_vec();
            }
        }
        if !cands.is_empty() {
            let mut prenode = Some(d_obj);
            return self.resolve_call(
                c,
                (&cands, &vec![env; cands.len()]),
                &d_name,
                (Some(&mut ov), &mut prenode),
                (entryreach, None),
                expected,
            );
        }
        self.no_array_join(&ov);
        if let Some(bd) = bd
            && (bd.flags & BF_PROPERTY) == 0
        {
            self.ref_copy_warnings(&ov);
            let mut argnodes = self.arg_nodes(c);
            let v = self.check_builtin(c, bd, &mut argnodes, Some(&mut ov));
            self.set_arg_nodes(c, &argnodes);
            return v;
        }
        if bd.is_some() {
            self.error(c, format!(".{d_name} is a property, not a call"));
        }
        if self.lacks_by_error(rt) {
            self.abandon();
        }
        // At the member's name, where `a.m` ends.
        let msg = format!("unknown function or member: {d_name}");
        let at = self.ast.nodes[d].end;
        if at.line > 0 {
            self.error_line(at, msg);
        }
        self.error(c, msg)
    }

    pub fn ref_arg(&mut self, a: &mut NodeId, v: &mut Val) {
        if self.is_non_fixed_lvalue(v) && !v.storagebranches && self.referenceable(*a, v) {
            *a = self.auto_ref(*a, v, true);
        } else if self.user_ref_of(*a) && self.is_non_fixed_ref(v) {
            let child = match &self.ast.nodes[*a].kind {
                NodeKind::Unary { expr, .. } => *expr,
                _ => *a,
            };
            let s = self.expr_str(child);
            self.warn(
                *a,
                format!("redundant &: {s} is passed by reference without it (§4.1)"),
            );
        }
    }

    pub fn param_default_env(&mut self, mi: &MatchInfo) -> Option<FnSpecId> {
        let sf = mi.sf.expect("MatchInfo must have a function");
        let env = self.ast.new_fun_val_env(sf);
        self.ast.fnspecs[env].bindings = mi.bindings.clone();
        let mut hidden: Vec<String> = self.ast.functions[sf]
            .generics
            .iter()
            .map(|g| g.name.clone())
            .collect();
        let mut sp_opt = mi.env;
        while let Some(sp) = sp_opt {
            let bindings = self.ast.fnspecs[sp].bindings.clone();
            for (name, ty) in &bindings {
                if !hidden.iter().any(|h| h == name) {
                    self.ast.fnspecs[env].bindings.push((name.clone(), *ty));
                }
            }
            for (name, _) in &bindings {
                hidden.push(name.clone());
            }
            let fnvals = self.ast.fnspecs[sp].fn_vals.clone();
            for (name, _) in &fnvals {
                hidden.push(name.clone());
            }
            sp_opt = self.ast.fnspecs[sp].lex_parent;
        }
        Some(env)
    }

    pub fn in_param_default<F: FnOnce(&mut Self)>(
        &mut self,
        c: NodeId,
        mi: &MatchInfo,
        env: Option<FnSpecId>,
        param: usize,
        f: F,
    ) {
        let sf = mi.sf.expect("MatchInfo must have a function");
        self.each_default_in_place(|tc, fr| {
            if fr.defaultfn == Some(sf) && fr.defaultparam == param as isize {
                let pname = &tc.ast.functions[sf].params[param].name;
                let qname = &tc.ast.functions[sf].qname;
                tc.error(c, format!("the default of parameter {pname} of {qname} leads to this call, which takes it again (§7.1)"));
            }
        });
        let cur_real_spec = self.cur_real_frame().spec;
        let callline = self.ast.nodes[c].line;
        let mut fr = Frame::new();
        fr.spec = cur_real_spec;
        fr.lexspec = env;
        fr.isfunval = true;
        fr.isdefault = true;
        fr.scopebase = self.scopes.len();
        fr.varbase = self.vars.len();
        fr.callline = callline;
        fr.bodyidx = self.outerbodies.len();
        fr.defaultfn = Some(sf);
        fr.defaultparam = param as isize;
        if self.ast.functions[sf].is_nested
            && let Some(&site) = self.declsiteof.get(&(mi.env, sf))
        {
            fr.defaultsite = Some(site);
        }
        self.frames.push(fr);
        f(self);
        self.frames.pop();
    }

    pub fn add_param_defaults(
        &mut self,
        c: NodeId,
        best: &mut MatchInfo,
        argnodes: &mut Vec<NodeId>,
        argvals: &mut Vec<Val>,
        receiver: bool,
        env: Option<FnSpecId>,
    ) {
        let shift = if receiver { 1 } else { 0 };
        let p_count = best.paramtypes.len();
        if let Some(ci) = &mut self.ast.nodes[c].call_info {
            ci.first_default = best.nwritten - shift;
            ci.n_defaults = p_count - best.nwritten;
        }
        if let Some(pe) = self.cur.nodepath.last_mut()
            && pe.node == c
        {
            pe.discovering = true;
        }
        for i in best.nwritten..p_count {
            let sf = best.sf.unwrap();
            let p_def = self.ast.functions[sf].params[i].default_val.unwrap();
            let p_name = self.ast.functions[sf].params[i].name.clone();
            let p_ty = self.ast.functions[sf].params[i].ty;
            let pt = best.paramtypes[i];
            let d = clone_node(self.ast, p_def, &mut None);
            if let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind {
                args.insert(i - shift, d);
            }
            argnodes.insert(i, d);

            let mut v = Val::default();
            self.in_param_default(c, best, env, i, |tc| {
                let saved_argpath = tc.argpath;
                tc.argpath = Some(d);
                let want = super::diag_subst::is_branch_construct(tc.ast, d).then_some(pt);
                v = tc.check_v(d, want);
                tc.argpath = saved_argpath;
                let d_line = tc.ast.nodes[d].line;
                tc.require_complete(v.ty.unwrap(), d_line);
                let mut d_node = argnodes[i];
                tc.ref_arg(&mut d_node, &mut v);
                argnodes[i] = d_node;
                tc.ast.nodes[argnodes[i]].expr_type = v.ty;

                let mut nobindings = Vec::new();
                let mut tier = 0;
                tc.fitfail.clear();
                let is_slice = p_ty.is_some_and(|t| matches!(tc.ast.types[t].kind, TypeKind::Slice { .. }));
                if !is_slice { tc.no_array_join(&v); }
                if tc.unify_arg(pt, &mut v, &mut nobindings, &mut tier, None).is_none() {
                    let pt_str = tc.type_str(pt);
                    let v_str = if tc.fitfail.is_empty() { format!("it is {}", tc.type_str(v.ty.unwrap())) } else { tc.fitfail.clone() };
                    tc.error(d, format!("the default of parameter {p_name} cannot be passed as {pt_str}: {v_str}"));
                }
                let mut d_node = argnodes[i];
                tc.bind_branch_by_ref(&mut d_node, &mut v, pt, p_ty);
                argnodes[i] = d_node;
            });
            if let NodeKind::Call { args, .. } = &mut self.ast.nodes[c].kind {
                args[i - shift] = argnodes[i];
            }
            argvals.insert(i, v);
        }
        if let Some(pe) = self.cur.nodepath.last_mut()
            && pe.node == c
        {
            pe.discovering = false;
        }
    }
}
