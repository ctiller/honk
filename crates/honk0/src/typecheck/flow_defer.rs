use std::collections::HashMap;

use crate::ast::*;
use crate::clone::walk::{named_result_of, run_children};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_defer(&mut self, d: NodeId) {
        let real_fi = self.real_frame_index();
        if self.frames.last().is_some_and(|f| f.isdefault)
            || self.frames[real_fi].sf.is_none()
            || self.frames[real_fi].spec.is_none()
        {
            self.error(
                d,
                "defer outside of a function: a global initializer has no scope exit (§6.6)",
            );
        }
        let spec = self.frames[real_fi].spec.unwrap();
        self.ast.fnspecs[spec].has_defer = true;
        let saved = self.save_flow();
        for e in &saved.locals {
            if self.ast.vardefs[e.var].is_var {
                self.ast.vardefs[e.var].narrowed = None;
            }
        }
        let globals = self.ast.globals.clone();
        for g in globals {
            if matches!(self.ast.nodes[g].kind, NodeKind::VarDecl { .. }) {
                for &v in &self.ast.nodes[g].defs {
                    if self.ast.vardefs[v].is_var {
                        self.ast.vardefs[v].narrowed = None;
                    }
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
        self.restore_flow(&saved);
        self.ast.nodes[d].expr_type = Some(self.ast.void_type);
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

        let mut callees: HashMap<FnSpecId, Vec<FnSpecId>> = HashMap::new();
        let mut rfvia: HashMap<FnSpecId, FnSpecId> = HashMap::new();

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

        for sp in 0..self.ast.fnspecs.len() {
            let Some(body) = self.ast.fnspecs[sp].body else {
                continue;
            };
            let mut to = Vec::new();
            collect(self.ast, body, &mut to);
            callees.insert(sp, to);
            if !self.ast.fnspecs[sp].needs.is_empty() {
                rfvia.insert(sp, sp);
            }
        }

        let mut changed = true;
        while changed {
            changed = false;
            for (&sp, ks) in &callees {
                if rfvia.contains_key(&sp) {
                    continue;
                }
                for &k in ks {
                    if rfvia.contains_key(&k) {
                        rfvia.insert(sp, k);
                        changed = true;
                        break;
                    }
                }
            }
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
                    for &k in &ks {
                        if !rfvia.contains_key(&k) {
                            continue;
                        }
                        let mut chain = String::new();
                        let mut s = k;
                        while rfvia[&s] != s {
                            let next = rfvia[&s];
                            let qname = &tc.ast.functions[tc.ast.fnspecs[next].sf].qname;
                            chain.push_str(&format!(" calls {qname}, which"));
                            s = next;
                        }
                        let k_qname = &tc.ast.functions[tc.ast.fnspecs[k].sf].qname;
                        tc.error(
                            d,
                            format!(
                                "defer body calls {k_qname}, which{chain} uses a long-distance return (a `return ... from` site, a frame one passes through, or a catch, §7.9): a defer body runs while such a return may be in flight (§6.6)"
                            ),
                        );
                    }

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
