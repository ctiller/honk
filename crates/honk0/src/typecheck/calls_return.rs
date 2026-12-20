use crate::ast::*;
use crate::clone::clone_tree;
use crate::diag::Line;

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_return(&mut self, r: NodeId) {
        if self.frames.last().is_some_and(|f| f.isdefault) {
            self.error(r, "return outside of a function");
        }
        let (from, ns, mut vals_nodes) = match &self.ast.nodes[r].kind {
            NodeKind::Return { vals, from, ns } => (from.clone(), ns.clone(), vals.clone()),
            _ => (String::new(), String::new(), Vec::new()),
        };
        let mut tf: isize = -1;
        if !from.is_empty() {
            let mut env = None;
            let mut targets = self.lookup_local_fns(&from, &mut env);
            if targets.is_empty() {
                targets = self
                    .ast
                    .surface
                    .return_targets
                    .get(&crate::clone::origin_of(self.ast, r))
                    .cloned()
                    .unwrap_or_default();
            }
            if targets.is_empty() {
                targets = self
                    .ast
                    .lookup_functions_in(&from, &ns, self.std_here())
                    .to_vec();
            }
            if targets.is_empty() {
                self.error(r, format!("return from {from}: unknown function"));
            }
            for i in (1..self.frames.len()).rev() {
                if tf >= 0 {
                    break;
                }
                if self.frames[i].isfunval || self.frames[i].sf.is_none() {
                    continue;
                }
                let mut f = self.frames[i].sf;
                while let Some(sf) = f {
                    if targets.contains(&sf) {
                        tf = i as isize;
                        let origin = crate::clone::origin_of(self.ast, r);
                        self.ast.surface.return_from.insert(origin, sf);
                        break;
                    }
                    f = self.ast.functions[sf].handled_original;
                }
            }
            if tf < 0 && self.foreign_returns {
                for v in vals_nodes {
                    self.check_v(v, None);
                }
                self.reachable = false;
                return;
            }
            if tf < 0 {
                self.error(r, format!("return from {from}: no enclosing call of {from} on this compile-time call path"));
            }
        } else if self.frames[self.region_owner_frame()].isfunval {
            let fv = self.region_owner_frame();
            let named = self.named_spec(self.frames[fv].lexspec);
            if named.is_none() {
                self.error(r, "return outside of a function");
            }
            tf = self.frame_of_spec(named);
            if tf < 0 {
                self.error(r, "cannot resolve the enclosing function of this value");
            }
        } else {
            tf = self.region_owner_frame() as isize;
            if self.frames[tf as usize].sf.is_none() {
                self.error(r, "return outside of a function");
            }
        }
        let tf_idx = tf as usize;
        if self.deferbodies > 0 && self.in_defer_body() {
            self.error(r, "return cannot leave a defer body (§6.6)");
        }
        let tspec = self.frames[tf_idx].spec.unwrap();
        self.ast.nodes[r].target = self.frames[tf_idx].sf;
        self.ast.nodes[r].target_spec = Some(tspec);
        for i in tf_idx + 1..self.frames.len() {
            if let Some(sp) = self.frames[i].spec {
                self.add_need(sp, tspec);
            }
        }
        let mut vals = Vec::new();
        let mut diverged = false;
        let mut become_void = false;
        let rets_known = self.ast.fnspecs[tspec].rets_known;
        let tspec_rets = self.ast.fnspecs[tspec].rets.clone();
        let expectone = |i: usize| -> Option<TypeId> {
            if rets_known && i < tspec_rets.len() {
                Some(tspec_rets[i])
            } else {
                None
            }
        };
        let prev_constslot = self.constslot;
        self.constslot = false;
        let prev_inreturn = self.inreturn;
        self.inreturn = true;
        let prev_retframe = self.retframe.replace(tf_idx);
        let prev_become = self.become_call;
        if ns == crate::parser::capability::EXIT_BECOME && vals_nodes.len() == 1 {
            self.become_call = Some((vals_nodes[0], tspec));
            self.become_ops.insert(vals_nodes[0]);
        }
        if vals_nodes.len() == 1 {
            let one = if rets_known && tspec_rets.len() == 1 {
                Some(tspec_rets[0])
            } else {
                None
            };
            let saved_retval = self.retvalnode;
            self.retvalnode = if tf_idx == self.frames.len() - 1 {
                Some(vals_nodes[0])
            } else {
                None
            };
            let rdest0 = self.result_dest(tspec, 0);
            let saved_dst = std::mem::replace(&mut self.curdst, rdest0);
            let saved_mdn = self.multidestnode;
            self.multidestnode = Some(vals_nodes[0]);
            let n_dests = 1.max(tspec_rets.len());
            let mut dests = Vec::with_capacity(n_dests);
            for i in 0..n_dests {
                dests.push(self.result_dest(tspec, i));
            }
            let saved_md = std::mem::replace(&mut self.multidests, dests);
            let v = if rets_known {
                self.check_value(&mut vals_nodes[0], one, false, false, false)
            } else {
                self.check_inferred_result(&mut vals_nodes[0], tspec)
            };
            self.multidests = saved_md;
            self.multidestnode = saved_mdn;
            self.curdst = saved_dst;
            self.retvalnode = saved_retval;
            let is_multi_call =
                matches!(&self.ast.nodes[vals_nodes[0]].kind, NodeKind::Call { .. })
                    && self.ast.nodes[vals_nodes[0]]
                        .call_info
                        .as_ref()
                        .map_or(0, |ci| ci.ret_types.len())
                        > 1;
            if is_multi_call {
                vals = self.lastcallrets.clone();
                if rets_known && vals.len() == tspec_rets.len() {
                    for i in 0..vals.len() {
                        let rt = tspec_rets[i];
                        self.require_copyable(&vals[i], vals_nodes[0], rt);
                        if !self.keeps_ref(&vals[i], Some(rt)) {
                            vals[i] = self.decay_ref(&vals[i]);
                            self.no_rel_ref_copy(vals_nodes[0], rt, i, None, None);
                        }
                        self.must_fit(&mut vals[i], vals_nodes[0], rt);
                    }
                }
            } else if v.ty == Some(self.ast.void_type) && !self.reachable {
                // `return abort(..)` never returns: it types as the result.
                diverged = true;
            } else if v.ty == Some(self.ast.void_type)
                && ns == crate::parser::capability::EXIT_BECOME
                && (!rets_known || tspec_rets.is_empty())
            {
                // `become f(..)` of a function with no result, from one
                // (§7.12): the call, then a return.
                become_void = true;
            } else {
                if v.ty == Some(self.ast.void_type) {
                    if ns == crate::parser::capability::TAIL_FORWARD {
                        let sf_name = &self.ast.functions[self.frames[tf_idx].sf.unwrap()].name;
                        self.error(r, format!("function {sf_name} must return value(s)"));
                    }
                    self.error(r, "cannot return a valueless expression");
                }
                vals.push(v);
            }
        } else {
            for (i, node) in vals_nodes.iter_mut().enumerate() {
                let rdest_i = self.result_dest(tspec, i);
                let saved_dst = std::mem::replace(&mut self.curdst, rdest_i);
                let v = if rets_known {
                    self.check_value(node, expectone(i), false, false, false)
                } else {
                    self.check_inferred_result(node, tspec)
                };
                self.curdst = saved_dst;
                if v.ty == Some(self.ast.void_type) {
                    self.error(r, "cannot return a valueless expression");
                }
                vals.push(v);
            }
        }
        if diverged {
            self.ast.nodes[r].kind = NodeKind::Block {
                stmts: vals_nodes,
                tail: None,
                broken_at: -1,
            };
        } else if become_void {
            let line = self.ast.nodes[r].line;
            let ret = self.ast.new_node(
                NodeKind::Return {
                    vals: Vec::new(),
                    from: String::new(),
                    ns,
                },
                line,
            );
            self.ast.nodes[ret].target = self.ast.nodes[r].target;
            self.ast.nodes[ret].target_spec = self.ast.nodes[r].target_spec;
            self.ast.nodes[ret].expr_type = Some(self.ast.void_type);
            self.ast.nodes[r].kind = NodeKind::Block {
                stmts: vec![vals_nodes[0], ret],
                tail: None,
                broken_at: -1,
            };
        } else if let NodeKind::Return {
            vals: ref mut r_vals,
            ..
        } = self.ast.nodes[r].kind
        {
            *r_vals = vals_nodes;
        }
        self.inreturn = prev_inreturn;
        self.retframe = prev_retframe;
        self.become_call = prev_become;
        self.constslot = prev_constslot;
        if vals.is_empty() && rets_known && !tspec_rets.is_empty() && !diverged {
            let sf_name = &self.ast.functions[self.frames[tf_idx].sf.unwrap()].name;
            self.error(r, format!("function {sf_name} must return value(s)"));
        }
        if !vals.is_empty() || !rets_known {
            if tf_idx != self.frames.len() - 1 {
                for (i, v) in vals.iter_mut().enumerate() {
                    if self.frames.last().is_some_and(|f| f.isfunval) {
                        self.return_through_calls(v, tf_idx, r);
                        continue;
                    }
                    // A reference adapted to a value result is copied out.
                    if rets_known
                        && let Some(&rt) = tspec_rets.get(i)
                        && !self.ast.types[rt].is_ref_or_slice()
                        && !self.holds_plain_ref(rt)
                    {
                        continue;
                    }
                    let isrs = v.ty.is_some_and(|t| self.ast.types[t].is_ref_or_slice());
                    if !isrs && !v.ty.is_some_and(|t| self.holds_plain_ref(t)) {
                        continue;
                    }
                    let roots = if isrs {
                        v.as_roots().clone()
                    } else {
                        self.contents_of(v)
                    };
                    if roots
                        .alts
                        .iter()
                        .any(|a| a.root.is_some_and(|rt| !self.outlives_frame(rt, tf_idx)))
                    {
                        self.error(r, "a reference carried by a long-distance return outlives the variable owning its target");
                    }
                }
            }
            self.record_return(tspec, &mut vals, r);
        }
        self.note_exit(tf_idx, None);
        self.reachable = false;
    }

    pub fn ensure_thread_spec(&mut self, sf: FnId, l: Line, worker_at: Line) -> FnSpecId {
        if self.ast.functions[sf].broken_sig {
            self.abandon();
        }
        let sf_name = self.ast.functions[sf].name.clone();
        if self.ast.functions[sf].is_extern {
            self.error_line(
                worker_at,
                format!("worker {sf_name} is an extern fn, which has no body to run (§11.2)"),
            );
        }
        if !self.ast.functions[sf].generics.is_empty() {
            self.error_line(l, format!("worker {sf_name} cannot be generic"));
        }
        if self.ast.functions[sf].has_rets {
            self.error_line(l, format!("worker {sf_name} cannot return values"));
        }
        self.ast.functions[sf].is_thread = true;
        let params = self.ast.functions[sf].params.clone();
        let sf_line = self.ast.functions[sf].line;
        let mut arg_types = Vec::new();
        for p in &params {
            if let Some(dv) = p.default_val {
                let dl = self.ast.nodes[dv].line;
                self.error_line(dl, format!("worker parameter {} cannot have a default: thread_spawn passes every argument (§11.2)", p.name));
            }
            let Some(pty) = p.ty else {
                self.error_line(l, format!("worker {sf_name} needs fully typed parameters"));
            };
            let t = self.subst(pty);
            self.validate_type(t, sf_line, ValidPos::Param);
            if !self.is_flat(t) {
                let ts = self.type_str(t);
                self.error_line(
                    l,
                    format!("worker parameters must be flat (§11.2), not {ts}"),
                );
            }
            arg_types.push(t);
        }
        if !self.ast.functions[sf].specs.is_empty() {
            let sp0 = self.ast.functions[sf].specs[0];
            if self.ast.fnspecs[sp0].failed {
                self.abandon();
            }
            return sp0;
        }
        let spec = self.ast.new_fn_spec(sf);
        self.ast.fnspecs[spec].arg_types = arg_types;
        let n_args = self.ast.fnspecs[spec].arg_types.len();
        self.ast.fnspecs[spec]
            .roots
            .resize(n_args, RootArg::default());
        self.ast.fnspecs[spec].views.resize(
            n_args,
            RootArg {
                cls: -1,
                ..Default::default()
            },
        );
        self.ast.functions[sf].specs.push(spec);
        self.check_spec_body(spec, None, l, None);
        spec
    }

    pub fn check_fun_val_call(
        &mut self,
        c: NodeId,
        fb: &FnValBind,
        expected: Option<TypeId>,
    ) -> Val {
        let (tyargs, args, trailing) = match &self.ast.nodes[c].kind {
            NodeKind::Call {
                tyargs,
                args,
                trailing,
                ..
            } => (tyargs.clone(), args.clone(), *trailing),
            _ => (Vec::new(), Vec::new(), None),
        };
        if trailing.is_some() {
            self.error(
                c,
                "a function value call cannot itself take a trailing block",
            );
        }
        if let Some(named) = fb.named {
            let cands = if !fb.set.is_empty() {
                fb.set.clone()
            } else {
                vec![named]
            };
            let name = self.ast.functions[named].name.clone();
            let mut nopre: Option<NodeId> = None;
            return self.resolve_call(
                c,
                (&cands, &vec![fb.env; cands.len()]),
                &name,
                (None, &mut nopre),
                (self.reachable, None),
                expected,
            );
        }
        let fv = fb.fv.expect("fun val call without fv");
        let entryreach = self.reachable;
        self.cur.kills.clear();
        if !tyargs.is_empty() {
            self.error(c, "a block takes no type arguments");
        }
        let mut argvals = Vec::with_capacity(args.len());
        for a in &args {
            let prev_argpath = self.argpath.replace(*a);
            let v = self.check_v(*a, None);
            self.argpath = prev_argpath;
            self.ast.nodes[*a].expr_type = v.ty;
            argvals.push(v);
        }
        let (fv_params, fv_explicit_params, fv_body) = match &self.ast.nodes[fv].kind {
            NodeKind::FunVal {
                params,
                explicit_params,
                body,
            } => (params.clone(), *explicit_params, *body),
            _ => (Vec::new(), false, 0),
        };
        let mut params = Vec::new();
        if fv_explicit_params {
            params = fv_params;
            if params.len() != argvals.len() {
                self.error(
                    c,
                    format!(
                        "this function value takes {} argument(s), {} given",
                        params.len(),
                        argvals.len()
                    ),
                );
            }
        } else if !argvals.is_empty() {
            self.error(
                c,
                "a block with arguments needs named parameters (x => ...)",
            );
        }
        let mut ptypes = Vec::with_capacity(params.len());
        let c_line = self.ast.nodes[c].line;
        for i in 0..params.len() {
            if let Some(pty) = params[i].ty {
                let t = self.subst_env(pty, fb.env);
                self.validate_type(t, c_line, ValidPos::Param);
                ptypes.push(t);
            } else {
                let nt = self.natural_type(&argvals[i]);
                if nt.is_none() || nt == Some(self.ast.void_type) || nt == Some(self.fntype) {
                    self.error(args[i], "cannot infer a type for this argument");
                }
                ptypes.push(nt.unwrap());
            }
            if params[i]
                .ty
                .is_none_or(|t| !matches!(self.ast.types[t].kind, TypeKind::Slice { .. }))
            {
                self.no_array_join(&argvals[i]);
            }
        }
        self.ref_slice_args(&mut argvals, &ptypes, c_line);
        let argsreach = self.reachable;
        self.reachable = entryreach;
        {
            let saved_dst = std::mem::take(&mut self.curdst);
            for i in 0..ptypes.len() {
                let byref = argvals[i].storagebranches
                    && matches!(self.ast.types[ptypes[i]].kind, TypeKind::Ref { .. });
                if !byref {
                    self.ref_copy_warnings(&argvals[i]);
                }
                let viewed = self.viewed_whole(args[i], &argvals[i], ptypes[i]);
                let mut arg_node = args[i];
                let v = self.check_arg(&mut arg_node, Some(ptypes[i]));
                if arg_node != args[i]
                    && let NodeKind::Call {
                        args: ref mut c_args,
                        ..
                    } = self.ast.nodes[c].kind
                {
                    c_args[i] = arg_node;
                }
                if byref || viewed {
                    argvals[i] = v;
                }
            }
            self.curdst = saved_dst;
        }
        self.reachable = self.reachable && argsreach;
        let named = self.named_spec(fb.env);
        let sf_fallback = named
            .map(|n| self.ast.fnspecs[n].sf)
            .or(self.cur_real_frame().sf)
            .unwrap_or(0);
        let env = self.ast.new_fun_val_env(sf_fallback);
        self.ast.fnspecs[env].sf = named.map(|n| self.ast.fnspecs[n].sf).unwrap_or(0);
        self.ast.fnspecs[env].lex_parent = fb.env;
        let writer = named
            .map(|n| self.ast.fnspecs[n].sf)
            .or(self.cur_real_frame().sf);
        if let Some(t) = self.text_fn() {
            let writer_is_cf = writer.is_some_and(|w| self.ast.functions[w].checkfree);
            if Some(t) != writer && self.ast.functions[t].checkfree && !writer_is_cf {
                // A block literal is judged on its own body (proofs §4.1):
                // the evidence it uses, and its bounds checks (§10.5).
                let orig = crate::clone::origin_of(self.ast, fv);
                let tsf = &self.ast.functions[t];
                let property = if !tsf.verified_props.iter().any(|p| p == "abortfree")
                    && tsf.verified_props.iter().any(|p| p == "total")
                {
                    "total"
                } else {
                    "abortfree"
                };
                if let Some(&(at, e)) = self
                    .ast
                    .surface
                    .block_evidence
                    .get(&orig)
                    .and_then(|uses| uses.first())
                {
                    self.error_line(at, format!("verified({property}) forbids {e}"));
                }
                let entry = (t, self.ast.nodes[fv].line, self.ast.nodes[fv].end);
                if !self.ast.surface.checkfree_blocks.contains(&entry) {
                    self.ast.surface.checkfree_blocks.push(entry);
                }
            }
        }
        let mut f = Frame::new();
        f.sf = writer;
        f.spec = self.cur_real_frame().spec;
        f.lexspec = Some(env);
        f.lexframe = fb.env.map_or(0, |e| self.lex_frame(Some(e)));
        f.scopebase = self.scopes.len();
        f.varbase = self.vars.len();
        f.callline = c_line;
        f.expansiontrace = self.ast.nodes[c].expansion_trace.to_string();
        f.isfunval = true;
        f.bodyidx = self.outerbodies.len();
        self.frames.push(f);
        self.push_scope(ScopeKind::Fn, None);
        let mut fv_params_defs = Vec::with_capacity(params.len());
        for i in 0..params.len() {
            let vd = self.new_var(
                &params[i].name,
                Some(ptypes[i]),
                c_line,
                params[i].is_var,
                None,
            );
            self.ast.vardefs[vd].assigned = true;
            self.ast.vardefs[vd].maybe_assigned = true;
            if self.ast.types[ptypes[i]].is_ref_or_slice() {
                self.bind_ref_provenance(vd, &argvals[i]);
                if self.ast.types[ptypes[i]].cq {
                    self.ast.vardefs[vd].ref_prov.writable = false;
                }
            } else if self.holds_plain_ref(ptypes[i]) {
                self.note_holder_binding(vd, &argvals[i], args[i]);
            }
            if argvals[i].r#unsized && params[i].ty.is_none() && !params[i].is_var {
                self.ast.vardefs[vd].r#unsized = true;
                self.ast.vardefs[vd].unsized_origin = argvals[i].unsized_param;
            }
            fv_params_defs.push(vd);
        }
        let ci = self.ast.nodes[c].call_info.get_or_insert_with(Box::default);
        ci.fv_params = fv_params_defs;
        let cloned_body = clone_tree(self.ast, fv_body);
        self.ast.nodes[c]
            .call_info
            .get_or_insert_with(Box::default)
            .fv_body = Some(cloned_body);
        self.blockpos.push(BlockPos {
            block: cloned_body,
            idx: 0,
            scopeidx: self.scopes.len() - 1,
        });
        self.check_stmts(cloned_body);
        let mut v = self.void_val();
        let resultdest = self.callresultdsts.first().cloned().unwrap_or_default();
        let mut needslocation = false;
        let body_tail = match &self.ast.nodes[cloned_body].kind {
            NodeKind::Block { tail, .. } => *tail,
            _ => None,
        };
        if let Some(mut tail) = body_tail {
            if self.is_valueless_tail(tail) {
                self.check_stmt_expr(tail);
            } else {
                if let Some(last_frame) = self.frames.last_mut() {
                    last_frame.tailvalue = true;
                }
                let mut dest = resultdest.clone();
                dest.track_used = true;
                let saved_dst = std::mem::replace(&mut self.curdst, dest);
                v = self.check_value(&mut tail, None, false, false, false);
                if let NodeKind::Block {
                    tail: ref mut bt, ..
                } = self.ast.nodes[cloned_body].kind
                {
                    *bt = Some(tail);
                }
                needslocation = self.curdst.used;
                self.curdst = saved_dst;
                if let Some(vt) = v.ty {
                    self.no_rel_ref_copy(tail, vt, 0, None, None);
                }
            }
        }
        self.finish_block(cloned_body);
        if self.is_untyped_empty_array(v.ty) {
            let tail_err = body_tail.unwrap_or(cloned_body);
            self.error(tail_err, "cannot infer the element type of []: a block's value is checked without its call's destination type (§7.6); end the block with an annotated local instead, as in `let e: T[] = []; e`");
        }
        self.ast.nodes[cloned_body].expr_type = v.ty;
        if needslocation && !self.result_layout_fits(v.ty.unwrap_or(self.ast.void_type), expected) {
            self.error(c, "a block result containing relative links to its destination cannot change representation; construct the receiver's type in the block");
        }
        if needslocation && resultdest.fill {
            self.error(c, "a block result containing relative links to its destination cannot be a resize fill value, which is constructed once and copied");
        }
        if needslocation && resultdest.track_used {
            self.curdst.used = true;
        }
        self.pop_scope();
        self.frames.pop();
        self.cur.kills.clear();
        self.temp_copy(v)
    }

    /// Whether storage rooted at `rt` outlives the call in frame `fi`: it
    /// is not a local of that call or of one the return unwinds (a
    /// parameter of that call is its caller's storage).
    fn outlives_frame(&self, rt: VarDefId, fi: usize) -> bool {
        let vd = &self.ast.vardefs[rt];
        let depth = usize::try_from(vd.depth).unwrap_or(0);
        vd.is_global || depth < fi || (depth == fi && vd.is_param)
    }

    /// `become f(args)` (language §7.12): "No argument may be a reference,
    /// slice, or holder rooted in the function's own locals, by-value
    /// parameters, or temporaries".
    pub fn become_frame_args(&mut self, paramtypes: &[TypeId], argvals: &[Val], callnode: NodeId) {
        let Some((c, tspec)) = self.become_call else {
            return;
        };
        if c != callnode {
            return;
        }
        let args = self.ast.value_arg_nodes(callnode);
        for (i, &pt) in paramtypes.iter().enumerate() {
            let Some(v) = argvals.get(i) else { continue };
            let isrs = self.ast.types[pt].is_ref_or_slice();
            if (!isrs && !self.holds_plain_ref(pt)) || v.isnull {
                continue;
            }
            // A value that is no place, bound to a reference parameter,
            // lives in a temporary of this frame (`n * 2` for `i64&`).
            if matches!(self.ast.types[pt].kind, TypeKind::Ref { .. })
                && !v.lvalue
                && !v.strlit
                && v.ty.is_some_and(|t| !self.ast.types[t].is_ref_or_slice())
            {
                let at = args.get(i).copied().unwrap_or(callnode);
                self.error(
                    at,
                    "become cannot pass a temporary: it is rooted in this frame",
                );
            }
            let roots = if isrs {
                v.as_roots().clone()
            } else {
                self.contents_of(v)
            };
            let in_frame = |vd: &VarDef| {
                vd.is_temp
                    || (vd.owner_spec == Some(tspec)
                        && !(vd.is_param
                            && vd.ty.is_some_and(|t| self.ast.types[t].is_ref_or_slice())))
            };
            let Some(r) = roots
                .alts
                .iter()
                .filter_map(|a| a.root)
                .find(|&r| in_frame(&self.ast.vardefs[r]))
            else {
                continue;
            };
            let at = args.get(i).copied().unwrap_or(callnode);
            // (`&x` and `x[a..b]` name `x`, and a branch the variable.)
            let at = self.naming(at, r).unwrap_or_else(|| self.named_place(at));
            let name = match &self.ast.nodes[at].kind {
                NodeKind::Ident { name, .. } => name.clone(),
                _ if self.ast.vardefs[r].is_temp => "a temporary".to_string(),
                _ => self.ast.vardefs[r].name.clone(),
            };
            self.error(
                at,
                format!("become cannot pass {name}: it is rooted in this frame"),
            );
        }
    }

    /// `at` without the `&` or slicing that names a place in it.
    fn named_place(&self, mut at: NodeId) -> NodeId {
        while let NodeKind::Unary {
            op: crate::token::TType::BitAnd,
            expr: x,
        }
        | NodeKind::SliceExpr { obj: x, .. } = self.ast.nodes[at].kind
        {
            at = x;
        }
        at
    }

    /// The place naming variable `r` that `at` or one of its branches gives
    /// as its value.
    fn naming(&self, at: NodeId, r: VarDefId) -> Option<NodeId> {
        let at = self.named_place(at);
        match &self.ast.nodes[at].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                let (t, e) = (*then_b, *else_b);
                self.naming(t, r)
                    .or_else(|| e.and_then(|e| self.naming(e, r)))
            }
            NodeKind::MatchExpr { arms, .. } => arms
                .iter()
                .find_map(|a| a.body.and_then(|b| self.naming(b, r))),
            NodeKind::Block { tail, .. } => tail.and_then(|t| self.naming(t, r)),
            _ => (self.ast.nodes[at].vdef == Some(r)).then_some(at),
        }
    }
}
