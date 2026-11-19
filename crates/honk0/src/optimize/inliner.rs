use crate::ast::*;
use crate::diag::Line;

use super::state::*;

impl Inliner {
    pub fn cp(&mut self, opt: &mut Optimizer, n: NodeId) -> NodeId {
        self.cp_depth += 1;
        let r = self.cp1(opt, n);
        opt.ast.nodes[r].end = opt.ast.nodes[n].end;
        if self.at_site && opt.ast.stdlib_file(opt.ast.nodes[r].line.file_idx) {
            opt.ast.nodes[r].line = self.site;
            opt.ast.nodes[r].end = Line::default();
        }
        opt.ast.nodes[r].expr_type = opt.ast.nodes[n].expr_type;
        opt.ast.nodes[r].nobc = opt.ast.nodes[n].nobc;
        opt.ast.nodes[r].constant_zero_divisor = opt.ast.nodes[n].constant_zero_divisor;
        opt.ast.nodes[r].no_value = opt.ast.nodes[n].no_value;
        opt.ast.nodes[r].expansion_trace = opt.ast.nodes[n].expansion_trace.clone();
        if opt.ast.surface.temp_refs.contains(&n) {
            opt.ast.surface.temp_refs.insert(r);
        }

        self.cp_depth -= 1;
        if self.cp_depth == 0 {
            self.finish(opt);
        }
        r
    }

    pub fn cp_block(&mut self, opt: &mut Optimizer, b: NodeId) -> NodeId {
        self.cp(opt, b)
    }

    pub fn cp1(&mut self, opt: &mut Optimizer, n: NodeId) -> NodeId {
        let line = opt.ast.nodes[n].line;
        let kind = opt.ast.nodes[n].kind.clone();
        match kind {
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } => {
                crate::clone::clone_tree(opt.ast, n)
            }
            NodeKind::ConstFor { .. } => panic!("ConstFor during optimize Cp1"),
            NodeKind::BoolLit(b) => opt.ast.new_node(NodeKind::BoolLit(b), line),
            NodeKind::StrLit { val, multiline } => {
                opt.ast.new_node(NodeKind::StrLit { val, multiline }, line)
            }
            NodeKind::NullLit | NodeKind::SelfRef | NodeKind::Continue => {
                opt.ast.new_node(kind, line)
            }
            NodeKind::Defer(b) => {
                let blk = self.cp_block(opt, b);
                opt.ast.new_node(NodeKind::Defer(blk), line)
            }
            NodeKind::Ident { name, ns } => {
                let vdef = opt.ast.nodes[n].vdef;
                if let Some(vdef) = vdef
                    && let Some(&sub) = self.subst.get(&vdef)
                {
                    opt.propagated += 1;
                    let expr_type = opt.ast.nodes[n].expr_type;
                    return opt.clone_lit(sub, expr_type);
                }
                let remap_vdef = self.remap_opt(opt, vdef);
                let fnref = opt.ast.nodes[n].fnref;
                let c = opt.ast.new_node(NodeKind::Ident { name, ns }, line);
                opt.ast.nodes[c].vdef = remap_vdef;
                opt.ast.nodes[c].fnref = fnref;
                c
            }
            NodeKind::ArrayLit {
                elems,
                fill_val,
                fill_count,
                cap_expr,
            } => {
                let elems = elems.into_iter().map(|e| self.cp(opt, e)).collect();
                let fill_val = fill_val.map(|fv| self.cp(opt, fv));
                let fill_count = fill_count.map(|fc| self.cp(opt, fc));
                let cap_expr = cap_expr.map(|ce| self.cp(opt, ce));
                opt.ast.new_node(
                    NodeKind::ArrayLit {
                        elems,
                        fill_val,
                        fill_count,
                        cap_expr,
                    },
                    line,
                )
            }
            NodeKind::StructLit {
                ty,
                inits,
                default_all,
            } => {
                let sinst = opt.ast.nodes[n].sinst;
                let einst = opt.ast.nodes[n].einst;
                let variant = opt.ast.nodes[n].variant;
                let field_indices = opt.ast.nodes[n].field_indices.clone();
                let source_field_indices = opt.ast.nodes[n].source_field_indices.clone();
                let new_inits = inits
                    .into_iter()
                    .map(|fi| FieldInit {
                        name: fi.name,
                        val: self.cp(opt, fi.val),
                        from_default: fi.from_default,
                        expansion_binding: fi.expansion_binding,
                        accessor_owner: fi.accessor_owner,
                        name_at: fi.name_at,
                    })
                    .collect();
                let c = opt.ast.new_node(
                    NodeKind::StructLit {
                        ty,
                        inits: new_inits,
                        default_all,
                    },
                    line,
                );
                opt.ast.nodes[c].sinst = sinst;
                opt.ast.nodes[c].einst = einst;
                opt.ast.nodes[c].variant = variant;
                opt.ast.nodes[c].field_indices = field_indices;
                opt.ast.nodes[c].source_field_indices = source_field_indices;
                c
            }
            NodeKind::Unary { op, expr } => {
                let expr = self.cp(opt, expr);
                opt.ast.new_node(NodeKind::Unary { op, expr }, line)
            }
            NodeKind::Binary { op, lhs, rhs } => {
                let (l, r) = (self.cp(opt, lhs), self.cp(opt, rhs));
                opt.ast
                    .new_node(NodeKind::Binary { op, lhs: l, rhs: r }, line)
            }
            NodeKind::Dot {
                obj,
                name,
                ns,
                incomplete,
            } => {
                let field_idx = opt.ast.nodes[n].field_idx;
                let member = opt.ast.nodes[n].member;
                let einst = opt.ast.nodes[n].einst;
                let variant = opt.ast.nodes[n].variant;
                let o = self.cp(opt, obj);
                let c = opt.ast.new_node(
                    NodeKind::Dot {
                        obj: o,
                        name,
                        ns,
                        incomplete,
                    },
                    line,
                );
                opt.ast.nodes[c].field_idx = field_idx;
                opt.ast.nodes[c].member = member;
                opt.ast.nodes[c].einst = einst;
                opt.ast.nodes[c].variant = variant;
                c
            }
            NodeKind::Call {
                callee,
                tyargs,
                args,
                trailing,
            } => {
                let new_callee = self.cp(opt, callee);
                let new_args = args.into_iter().map(|a| self.cp(opt, a)).collect();
                let ci_opt = opt.ast.nodes[n].call_info.clone();
                let c = opt.ast.new_node(
                    NodeKind::Call {
                        callee: new_callee,
                        tyargs,
                        args: new_args,
                        trailing,
                    },
                    line,
                );
                if let Some(ci) = ci_opt {
                    let fv_params = ci
                        .fv_params
                        .into_iter()
                        .map(|p| self.remap(opt, p))
                        .collect();
                    let fv_body = ci.fv_body.map(|b| self.cp_block(opt, b));
                    let default_init = ci.default_init.map(|di| self.cp(opt, di));
                    let nested = ci
                        .spec
                        .is_some_and(|s| opt.ast.fnspecs[s].lex_parent.is_some())
                        || ci
                            .dispatch
                            .iter()
                            .any(|&d| opt.ast.fnspecs[d].lex_parent.is_some());
                    if nested {
                        self.nested_copies.push((n, c));
                    }
                    opt.ast.nodes[c].call_info = Some(Box::new(CallInfo {
                        spec: ci.spec,
                        dispatch: ci.dispatch,
                        dispatch_arg: ci.dispatch_arg,
                        builtin: ci.builtin,
                        fv_body,
                        default_init,
                        fv_params,
                        ret_types: ci.ret_types,
                        fv_remap: Vec::new(),
                        fmt_specs: ci.fmt_specs,
                        fmt_contexts: ci.fmt_contexts,
                        first_default: ci.first_default,
                        n_defaults: ci.n_defaults,
                        pool_check: ci.pool_check,
                        qtype: ci.qtype,
                        embedded_blob: ci.embedded_blob,
                        embedded_path: ci.embedded_path,
                    }));
                }
                c
            }
            NodeKind::Index { obj, idx } => {
                let (o, i) = (self.cp(opt, obj), self.cp(opt, idx));
                opt.ast.new_node(NodeKind::Index { obj: o, idx: i }, line)
            }
            NodeKind::SliceExpr {
                obj,
                lo,
                hi,
                lo_from_end,
                hi_from_end,
            } => {
                let cmp_view = opt.ast.nodes[n].cmp_view;
                let o = self.cp(opt, obj);
                let l = lo.map(|x| self.cp(opt, x));
                let h = hi.map(|x| self.cp(opt, x));
                let c = opt.ast.new_node(
                    NodeKind::SliceExpr {
                        obj: o,
                        lo: l,
                        hi: h,
                        lo_from_end,
                        hi_from_end,
                    },
                    line,
                );
                opt.ast.nodes[c].cmp_view = cmp_view;
                c
            }
            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => {
                let implicit = opt.ast.nodes[n].implicit;
                let to_type = opt.ast.nodes[n].to_type;
                let child = self.cp(opt, expr);
                let c = opt.ast.new_node(
                    NodeKind::AsCast {
                        expr: child,
                        ty,
                        unchecked,
                    },
                    line,
                );
                opt.ast.nodes[c].implicit = implicit;
                opt.ast.nodes[c].to_type = to_type;
                c
            }
            NodeKind::RangeExpr { lo, hi } => {
                let (l, h) = (self.cp(opt, lo), self.cp(opt, hi));
                opt.ast.new_node(NodeKind::RangeExpr { lo: l, hi: h }, line)
            }
            NodeKind::Block {
                stmts,
                tail,
                broken_at,
            } => {
                let stmts = stmts.into_iter().map(|st| self.cp(opt, st)).collect();
                let tail = tail.map(|t| self.cp(opt, t));
                opt.ast.new_node(
                    NodeKind::Block {
                        stmts,
                        tail,
                        broken_at,
                    },
                    line,
                )
            }
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => {
                let flat = opt.ast.nodes[n].flat;
                let c_cond = self.cp(opt, cond);
                let c_then = self.cp_block(opt, then_b);
                let c_else = else_b.map(|eb| self.cp(opt, eb));
                let c = opt.ast.new_node(
                    NodeKind::IfExpr {
                        cond: c_cond,
                        then_b: c_then,
                        else_b: c_else,
                    },
                    line,
                );
                opt.ast.nodes[c].flat = flat;
                c
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                let s = self.cp(opt, scrutinee);
                let new_arms = arms
                    .into_iter()
                    .map(|arm| {
                        let pat = arm.pat.map(|p| {
                            let items = p
                                .items
                                .into_iter()
                                .map(|pi| PatItem {
                                    lo: self.cp(opt, pi.lo),
                                    hi: pi.hi.map(|h| self.cp(opt, h)),
                                    variant_owner: pi.variant_owner,
                                })
                                .collect();
                            Pattern {
                                is_wildcard: p.is_wildcard,
                                items,
                                by_ref: p.by_ref,
                                binder: p.binder,
                                at: p.at,
                                binder_at: p.binder_at,
                            }
                        });
                        let binder = self.remap_opt(opt, arm.binder);
                        let body = arm.body.map(|b| self.cp(opt, b));
                        MatchArm {
                            pat,
                            body,
                            expansion: arm.expansion,
                            generated: arm.generated,
                            variants: arm.variants,
                            binder,
                            ranges: arm.ranges,
                        }
                    })
                    .collect();
                opt.ast.new_node(
                    NodeKind::MatchExpr {
                        scrutinee: s,
                        arms: new_arms,
                    },
                    line,
                )
            }
            NodeKind::EarlyBlock(body) => {
                let b = self.cp_block(opt, body);
                opt.ast.new_node(NodeKind::EarlyBlock(b), line)
            }
            NodeKind::While { cond, body } => {
                let (c, b) = (self.cp(opt, cond), self.cp_block(opt, body));
                opt.ast.new_node(NodeKind::While { cond: c, body: b }, line)
            }
            NodeKind::LoopExpr { body } => {
                let b = self.cp_block(opt, body);
                opt.ast.new_node(NodeKind::LoopExpr { body: b }, line)
            }
            NodeKind::ForLoop {
                by_ref,
                var,
                idx_var,
                idx_at,
                var_type,
                idx_type,
                iter,
                body,
            } => {
                let vdef = self.remap_opt(opt, opt.ast.nodes[n].vdef);
                let idx_def = self.remap_opt(opt, opt.ast.nodes[n].idx_def);
                let iter_kind = opt.ast.nodes[n].iter_kind;
                let it = self.cp(opt, iter);
                let b = self.cp_block(opt, body);
                let c = opt.ast.new_node(
                    NodeKind::ForLoop {
                        by_ref,
                        var,
                        idx_var,
                        idx_at,
                        var_type,
                        idx_type,
                        iter: it,
                        body: b,
                    },
                    line,
                );
                opt.ast.nodes[c].vdef = vdef;
                opt.ast.nodes[c].idx_def = idx_def;
                opt.ast.nodes[c].iter_kind = iter_kind;
                c
            }
            NodeKind::Return { vals, from, ns } => {
                let target = opt.ast.nodes[n].target;
                let target_spec = opt.ast.nodes[n].target_spec;
                let vs = vals.into_iter().map(|v| self.cp(opt, v)).collect();
                let r = opt
                    .ast
                    .new_node(NodeKind::Return { vals: vs, from, ns }, line);
                opt.ast.nodes[r].target = target;
                opt.ast.nodes[r].target_spec = target_spec;
                r
            }
            NodeKind::Break(val) => {
                let val = val.map(|x| self.cp(opt, x));
                opt.ast.new_node(NodeKind::Break(val), line)
            }
            NodeKind::VarDecl {
                is_var,
                is_const,
                is_global,
                is_pub,
                by_ref,
                results,
                names,
                ns,
                ty,
                inits,
                doc,
            } => {
                let reusable = opt.ast.nodes[n].reusable;
                let inline_arg = opt.ast.nodes[n].inline_arg;
                let defs_raw = opt.ast.nodes[n].defs.clone();
                let defs = defs_raw.into_iter().map(|d| self.remap(opt, d)).collect();
                let inits = inits.into_iter().map(|i| self.cp(opt, i)).collect();
                let c = opt.ast.new_node(
                    NodeKind::VarDecl {
                        is_var,
                        is_const,
                        is_global,
                        is_pub,
                        by_ref,
                        results,
                        names,
                        ns,
                        ty,
                        inits,
                        doc,
                    },
                    line,
                );
                opt.ast.nodes[c].reusable = reusable;
                opt.ast.nodes[c].inline_arg = inline_arg;
                opt.ast.nodes[c].defs = defs;
                c
            }
            NodeKind::Assign { op, lhs, rhs } => {
                let pointee = opt.ast.nodes[n].pointee;
                let (l, r) = (self.cp(opt, lhs), self.cp(opt, rhs));
                let c = opt
                    .ast
                    .new_node(NodeKind::Assign { op, lhs: l, rhs: r }, line);
                opt.ast.nodes[c].pointee = pointee;
                c
            }
            NodeKind::IncDec { op, lhs } => {
                let l = self.cp(opt, lhs);
                opt.ast.new_node(NodeKind::IncDec { op, lhs: l }, line)
            }
            NodeKind::InlineBlock { sf, spec, body } => {
                let b = self.cp_block(opt, body);
                opt.ast
                    .new_node(NodeKind::InlineBlock { sf, spec, body: b }, line)
            }
            NodeKind::FnDecl(sf) => opt.ast.new_node(NodeKind::FnDecl(sf), line),
            _ => panic!("unexpected node kind in cp1"),
        }
    }
}

impl<'a> Optimizer<'a> {
    pub fn try_inline(&mut self, c: NodeId) -> Option<NodeId> {
        if !self.can_inline {
            return None;
        }
        let (k_spec_id, c_builtin, has_dispatch, c_fv_remap) = {
            let ci = self.ast.nodes[c].call_info.as_ref()?;
            (
                ci.spec?,
                ci.builtin,
                !ci.dispatch.is_empty(),
                ci.fv_remap.clone(),
            )
        };
        if c_builtin >= 0 || has_dispatch {
            return None;
        }
        let k_live = self.ast.fnspecs[k_spec_id].live;
        let k_body = self.ast.fnspecs[k_spec_id].body?;
        if !k_live {
            return None;
        }
        let k_sf = self.ast.fnspecs[k_spec_id].sf;
        // A checkfree body is judged on its own, not with the arguments of
        // a call from code that is not checkfree (proofs §4.1).
        let into_checkfree = self
            .cur_spec
            .is_some_and(|c| self.ast.functions[self.ast.fnspecs[c].sf].checkfree);
        if self.ast.functions[k_sf].checkfree && !into_checkfree {
            return None;
        }
        // A program with a `stack(n)` budget runs on a stack of its own.
        if self
            .ast
            .surface
            .programs
            .get(&k_sf)
            .is_some_and(Option::is_some)
        {
            return None;
        }
        let k_uses = self.ast.fnspecs[k_spec_id].uses;

        let info = self
            .inline_info
            .get(&k_spec_id)
            .copied()
            .unwrap_or_default();
        let ncu_here = if self.loop_depth > 0 && self.cold_depth == 0 {
            self.ncu * Self::LOOP_NCU
        } else {
            self.ncu
        };
        let small = info.node_count < self.nc || info.node_count * k_uses < ncu_here;
        if info.no_inline {
            if info.c_inlinable && small && !self.ast.fnspecs[k_spec_id].out_of_line {
                self.ast.fnspecs[k_spec_id].c_inline = true;
            }
            return None;
        }
        if let Some(cur) = self.cur_spec {
            let cur_sf = self.ast.fnspecs[cur].sf;
            if self.ast.fnspecs[cur].in_cycle || self.ast.functions[cur_sf].is_rec {
                if info.c_inlinable && small && !self.ast.fnspecs[k_spec_id].out_of_line {
                    self.ast.fnspecs[k_spec_id].c_inline = true;
                }
                return None;
            }
        }
        if (!small && k_uses == 1 && self.cold_depth > 0)
            || !((k_uses == 1 && info.node_count <= Self::ONCE_MAX) || small)
            || self.depth + info.nest > Self::MAX_NEST
            || (info.nested_calls && self.cur_spec.is_none())
        {
            if !small && k_uses == 1 && self.cold_depth > 0 {
                self.ast.fnspecs[k_spec_id].out_of_line = true;
            }
            return None;
        }
        let arg_nodes = self.ast.value_arg_nodes(c);
        let k_params = self.ast.fnspecs[k_spec_id].params.clone();
        // (A temporary a const reference names is materialized at the call.)
        if arg_nodes.len() != k_params.len()
            || arg_nodes
                .iter()
                .any(|a| self.ast.surface.temp_refs.contains(a))
        {
            return None;
        }
        if !small && self.defer_once && self.branch_depth > 0 && self.loop_depth == 0 {
            self.deferred.push(k_spec_id);
            return None;
        }

        let mut inl = Inliner::new(k_spec_id, self.cur_spec);
        inl.keep_captured = info.nested_calls;
        inl.at_call_site(self, c);
        for (f, t) in c_fv_remap {
            inl.outer.insert(f, t);
        }
        let c_line = self.ast.nodes[c].line;
        let mut decls = Vec::new();
        for i in 0..k_params.len() {
            if let Some(vd) = inl.bind_arg(self, k_params[i], arg_nodes[i], c_line) {
                self.ast.nodes[vd].inline_arg = true;
                decls.push(vd);
            }
        }
        let body = inl.cp_block(self, k_body);
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            stmts.splice(0..0, decls);
        }
        let ib = self.ast.new_node(
            NodeKind::InlineBlock {
                sf: k_sf,
                spec: k_spec_id,
                body,
            },
            c_line,
        );
        let c_type = self.ast.nodes[c].expr_type;
        self.ast.nodes[ib].expr_type = c_type;
        self.inlined += 1;
        self.opt_block(body);

        let unwrap_ok = |ast: &Ast, v_id: NodeId, c_type: Option<TypeId>| -> bool {
            let v_type = ast.nodes[v_id].expr_type;
            if Self::same_type(ast, v_type, c_type) {
                return true;
            }
            if let (Some(a), Some(b)) = (v_type, c_type) {
                let (ta, tb) = (&ast.types[a], &ast.types[b]);
                std::mem::discriminant(&ta.kind) == std::mem::discriminant(&tb.kind)
                    && !matches!(ta.kind, TypeKind::Ref { .. } | TypeKind::Enum { .. })
            } else {
                false
            }
        };

        let (body_stmts, body_tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (Vec::new(), None),
        };

        if body_stmts.is_empty() {
            if let Some(tail_node) = body_tail {
                if !crate::clone::returns_to(self.ast, tail_node, k_sf)
                    && unwrap_ok(self.ast, tail_node, c_type)
                {
                    return Some(tail_node);
                }
            } else {
                return Some(self.empty_block(c));
            }
        } else if body_stmts.len() == 1 && body_tail.is_none() {
            let st0 = body_stmts[0];
            if let NodeKind::Return { vals, .. } = &self.ast.nodes[st0].kind
                && self.ast.nodes[st0].target == Some(k_sf)
            {
                if vals.is_empty() {
                    return Some(self.empty_block(c));
                }
                if vals.len() == 1
                    && !crate::clone::returns_to(self.ast, vals[0], k_sf)
                    && unwrap_ok(self.ast, vals[0], c_type)
                {
                    return Some(vals[0]);
                }
            }
        }

        Some(ib)
    }
}
