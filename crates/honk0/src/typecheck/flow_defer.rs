use crate::ast::*;
use crate::clone::walk::{named_result_of, run_children};

use super::state::*;

fn is_internal_call(ast: &Ast, n: NodeId, fn_name: &str, arg_pref: &str) -> bool {
    let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind else {
        return false;
    };
    if args.len() != 1 {
        return false;
    }
    let ok_fn = match &ast.nodes[*callee].kind {
        NodeKind::Dot { obj, name, .. } => {
            name == fn_name
                && matches!(&ast.nodes[*obj].kind, NodeKind::Ident { name: mname, .. } if mname == "platform")
        }
        NodeKind::Ident { name, ns, .. } => name == fn_name && (ns.is_empty() || ns == "platform"),
        _ => false,
    };
    if !ok_fn {
        return false;
    }
    matches!(&ast.nodes[args[0]].kind, NodeKind::Ident { name: an, .. } if an.starts_with(arg_pref))
}

fn is_internal_catch_defer_ast(ast: &Ast, d: NodeId) -> bool {
    let body = match ast.nodes[d].kind {
        NodeKind::Defer(b) => b,
        _ => d,
    };
    let st = match &ast.nodes[body].kind {
        NodeKind::Block { stmts, tail, .. } if stmts.len() == 1 && tail.is_none() => stmts[0],
        NodeKind::Block {
            stmts,
            tail: Some(t),
            ..
        } if stmts.is_empty() => *t,
        _ => body,
    };
    if is_internal_call(ast, st, "catch_end", "__catch_depth_") {
        return true;
    }
    matches!(&ast.nodes[st].kind, NodeKind::VarDecl { inits, .. } if inits.len() == 1 && is_internal_call(ast, inits[0], "check_set", "__chk_old_"))
}

impl<'a> TypeCheck<'a> {
    pub fn check_defer(&mut self, d: NodeId) {
        let real_fi = self.real_frame_index();
        let internal = is_internal_catch_defer_ast(self.ast, d);
        if !internal
            && (self.frames.last().is_some_and(|f| f.isdefault)
                || self.frames[real_fi].sf.is_none()
                || self.frames[real_fi].spec.is_none())
        {
            self.error(
                d,
                "defer outside of a function: a global initializer has no scope exit (§6.6)",
            );
        }
        if let Some(spec) = self.frames[real_fi].spec {
            self.ast.fnspecs[spec].has_defer = true;
        }
        let saved = self.save_flow();
        for e in &saved.locals {
            if self.ast.vardefs[e.var].is_var {
                self.ast.vardefs[e.var].narrowed = None;
            }
        }
        let globals = self.ast.globals.clone();
        for g in globals {
            for &v in &self.ast.nodes[g].defs {
                if self.ast.vardefs[v].is_var {
                    self.ast.vardefs[v].narrowed = None;
                }
            }
        }
        self.push_scope(ScopeKind::Defer, Some(d));
        self.deferbodies += 1;
        let body = match self.ast.nodes[d].kind {
            NodeKind::Defer(body) => body,
            _ => unreachable!(),
        };
        self.check_block_val(body, None, false);
        self.deferbodies -= 1;
        self.pop_scope();
        // What it assigns, run at each exit of the enclosing scope (§4.4,
        // §6.6): a defer that does not complete leaves the scope another
        // way, which its body's exits noted.
        if self.reachable {
            let mut fx = Vec::new();
            for e in &saved.locals {
                let d = &self.ast.vardefs[e.var];
                if d.assigned && !e.state.assigned {
                    fx.push((e.var, true));
                } else if d.maybe_assigned && !e.state.maybeassigned {
                    fx.push((e.var, false));
                }
            }
            if let Some(s) = self.scopes.last_mut() {
                s.defer_fx.extend(fx);
            }
        }
        self.restore_flow(&saved);
        self.ast.nodes[d].expr_type = Some(self.ast.void_type);
    }

    /// Deferred statements' assignments `fx` take effect.
    pub fn apply_defer_fx(&mut self, fx: &[(VarDefId, bool)]) {
        for &(v, sure) in fx {
            self.ast.vardefs[v].maybe_assigned = true;
            if sure {
                self.ast.vardefs[v].assigned = true;
            }
        }
    }

    /// What the deferred statements of every scope from `base` up run as a
    /// return or `return … from` leaves them (§6.6): the state it leaves
    /// with, undone by the returned list.
    pub fn leave_defers(&mut self, base: usize) -> Vec<(VarDefId, bool, bool)> {
        let mut undo = Vec::new();
        for i in base..self.scopes.len() {
            for k in 0..self.scopes[i].defer_fx.len() {
                let (v, sure) = self.scopes[i].defer_fx[k];
                let d = &self.ast.vardefs[v];
                undo.push((v, d.assigned, d.maybe_assigned));
                self.apply_defer_fx(&[(v, sure)]);
            }
        }
        undo
    }

    pub fn in_defer_body(&self) -> bool {
        let mut fi = self.frames.len() as isize - 1;
        while fi >= 0 {
            let ufi = fi as usize;
            let hi = if ufi + 1 < self.frames.len() {
                self.frames[ufi + 1].scopebase
            } else {
                self.scopes.len()
            };
            for i in (self.frames[ufi].scopebase..hi).rev() {
                if self.scopes[i].kind == ScopeKind::Defer {
                    return true;
                }
            }
            if !self.frames[ufi].isfunval {
                break;
            }
            fi = self.frames[ufi].lexframe;
        }
        false
    }

    pub fn note_defer_mention(&mut self, v: VarDefId) {
        let mut fi = self.frames.len() as isize - 1;
        let v_depth = self.depth(Some(v)) as usize;
        while fi >= 0 {
            let ufi = fi as usize;
            let hi = if ufi + 1 < self.frames.len() {
                self.frames[ufi + 1].scopebase
            } else {
                self.scopes.len()
            };
            for i in (self.frames[ufi].scopebase..hi).rev() {
                if i < v_depth {
                    break;
                }
                if self.scopes[i].kind != ScopeKind::Defer {
                    continue;
                }
                if let Some(d_node) = self.scopes[i].node {
                    let m = self.defermentions.entry(d_node).or_default();
                    if !m.contains(&v) {
                        m.push(v);
                    }
                }
            }
            fi = self.frames[ufi].lexframe;
        }
    }

    pub fn check_defers(&mut self) {
        let withdefers: Vec<FnSpecId> = (0..self.ast.fnspecs.len())
            .filter(|&sp| {
                self.ast.fnspecs[sp].has_defer
                    && self.ast.fnspecs[sp].body.is_some()
                    && !self.ast.fnspecs[sp].failed
            })
            .collect();
        if withdefers.is_empty() {
            return;
        }

        fn add(to: &mut Vec<FnSpecId>, k: Option<FnSpecId>) {
            if let Some(spec) = k
                && !to.contains(&spec)
            {
                to.push(spec);
            }
        }
        fn collect(ast: &Ast, n: NodeId, to: &mut Vec<FnSpecId>) {
            if let Some(ci) = &ast.nodes[n].call_info {
                if ci.builtin < 0 {
                    add(to, ci.spec);
                }
                for &k in &ci.dispatch {
                    add(to, Some(k));
                }
                for &(_, k) in &ci.fmt_specs {
                    add(to, Some(k));
                }
            }
            run_children(ast, n, |ch| collect(ast, ch, to));
        }

        for &sp in &withdefers {
            let rets = self.ast.fnspecs[sp].rets.clone();
            let sf = self.ast.fnspecs[sp].sf;
            let body = self.ast.fnspecs[sp].body.unwrap();
            let mut named = Vec::new();
            for (j, &ret_ty) in rets.iter().enumerate() {
                if self.class_of(ret_ty) != SizeClass::Fixed
                    && let Some(v) = named_result_of(self.ast, body, sf, rets.len(), j, None)
                {
                    named.push(v);
                }
            }

            fn walk_defers<F: FnMut(NodeId)>(ast: &Ast, n: NodeId, f: &mut F) {
                if matches!(ast.nodes[n].kind, NodeKind::Defer(_)) {
                    f(n);
                }
                run_children(ast, n, |ch| walk_defers(ast, ch, f));
            }
            let mut defers_in_body = Vec::new();
            walk_defers(self.ast, body, &mut |d| defers_in_body.push(d));

            for d in defers_in_body {
                let defer_body = match self.ast.nodes[d].kind {
                    NodeKind::Defer(b) => b,
                    _ => unreachable!(),
                };
                self.check_item(|tc| {
                    let mut ks = Vec::new();
                    collect(tc.ast, defer_body, &mut ks);
                    let sp_qname = tc.ast.functions[sf].qname.clone();
                    let why = |tc: &Self, v: VarDefId| -> String {
                        let v_name = &tc.ast.vardefs[v].name;
                        format!(
                            "{v_name}, which {sp_qname} returns by name and so builds at its destination (§7.3): a defer runs after the value is complete (§6.6)"
                        )
                    };

                    if let Some(mentions) = tc.defermentions.get(&d) {
                        for &v in mentions {
                            if named.contains(&v) {
                                let reason = why(tc, v);
                                tc.error(d, format!("defer body names {reason}"));
                            }
                        }
                    }
                    for &k in &ks {
                        for r in &tc.ast.fnspecs[k].env_reads {
                            if named.contains(&r.var) {
                                let reason = why(tc, r.var);
                                let k_qname = &tc.ast.functions[tc.ast.fnspecs[k].sf].qname;
                                tc.error(d, format!("defer body calls {k_qname}, which names {reason}"));
                            }
                        }
                    }
                });
            }
        }
    }
}
