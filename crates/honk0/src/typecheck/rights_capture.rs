//! Captures a nested function's call lends (§9.6, §9.7): a variable it
//! captures that holds references into what the call lends exclusively is
//! a live borrow beside that lend.

use crate::ast::*;

use super::rights::arg_path;
use super::state::*;

impl TypeCheck<'_> {
    pub fn captured_holder_lends(&mut self, c: NodeId, nodes: &[NodeId], vals: &[Val]) {
        let NodeKind::Call { callee, .. } = &self.ast.nodes[c].kind else {
            return;
        };
        let NodeKind::Ident { name, ns } = &self.ast.nodes[*callee].kind else {
            return;
        };
        if !ns.is_empty() {
            return;
        }
        let Some(&(_, f)) = self
            .localfns
            .iter()
            .rev()
            .find(|(_, f)| self.ast.functions[*f].name == *name)
        else {
            return;
        };
        let Some(body) = self.ast.functions[f].body else {
            return;
        };
        let callee_name = name.clone();
        let params: Vec<String> = self.ast.functions[f]
            .params
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let mut named = Vec::new();
        idents(self.ast, body, &mut named);
        named.retain(|n| !params.contains(n));
        named.sort();
        named.dedup();
        for (i, &n) in nodes.iter().enumerate() {
            if !self.ast.nodes[n].excl_at.is_some() && !self.has_excl_marker(n) {
                continue;
            }
            let Some(v) = vals.get(i) else { continue };
            let lent: Vec<VarDefId> = v.prov.alts.iter().filter_map(|a| a.root).collect();
            for x in &named {
                let Some(cv) = self.lookup_var(x, "", None) else {
                    continue;
                };
                let Some(t) = self.ast.vardefs[cv].ty else {
                    continue;
                };
                if self.ast.types[t].is_ref_or_slice() || !self.holds_plain_ref(t) {
                    continue;
                }
                for &a in &lent {
                    let mut wl = crate::diag::Line::default();
                    if self.holder_may_point_into((cv, a), None, 0, Some(&mut wl), None, None) {
                        let an = self.ast.vardefs[a].name.clone();
                        self.error(c, format!("cannot call {callee_name}: it shrinks {an} while {x} is still used, and {x} may refer into {an} (§9.6)"));
                    }
                }
            }
        }
    }

    /// A block literal that shrinks a variable it captures captures it
    /// exclusively, so passing the block is an excl use of it (§7.6, §9.6):
    /// beside the callee's own capture of it, and beside a view of it still
    /// used, whether by the block or after the call. Inside the block the
    /// excl capture is disjoint from its other captures.
    pub fn block_shrink_lends(&mut self, c: NodeId, nodes: &[NodeId]) {
        let NodeKind::Call {
            callee, trailing, ..
        } = self.ast.nodes[c].kind.clone()
        else {
            return;
        };
        let blocks: Vec<NodeId> = trailing
            .into_iter()
            .chain(nodes.iter().copied())
            .filter(|&n| matches!(self.ast.nodes[n].kind, NodeKind::FunVal { .. }))
            .collect();
        for fv in blocks {
            let NodeKind::FunVal { body, .. } = self.ast.nodes[fv].kind else {
                continue;
            };
            let mut shrunk = Vec::new();
            shrinks_in(self.ast, body, &mut shrunk);
            for x in shrunk {
                let Some(xv) = self.lookup_var(&x, "", None) else {
                    continue;
                };
                // The callee's own capture of it.
                if let NodeKind::Ident { name, ns } = &self.ast.nodes[callee].kind
                    && ns.is_empty()
                    && let Some(&(_, f)) = self
                        .localfns
                        .iter()
                        .rev()
                        .find(|(_, f)| self.ast.functions[*f].name == *name)
                    && let Some(fb) = self.ast.functions[f].body
                    && !self.ast.functions[f].params.iter().any(|p| p.name == x)
                    && self.mentions_name(fb, &x, &mut Default::default())
                {
                    let at = self.ast.nodes[fv].line;
                    self.error_line(at, format!("cannot lend {x} exclusively: it is also lent to another argument (§9.6)"));
                }
                // A view of it still used.
                let mut views = Vec::new();
                self.visible_vars(|tc, v| {
                    if v == xv {
                        return;
                    }
                    let Some(t) = tc.ast.vardefs[v].ty else {
                        return;
                    };
                    if tc.ast.types[t].is_ref_or_slice()
                        && tc.ast.vardefs[v].ref_prov.roots.any(|a| a.root == Some(xv))
                    {
                        views.push(v);
                    }
                });
                for w in views {
                    let wn = self.ast.vardefs[w].name.clone();
                    if self.mentions_name(body, &wn, &mut Default::default()) || self.used_after(w)
                    {
                        let (at, written) = (self.callee_name_at(c), self.callee_written(c));
                        self.error_line(at, format!("cannot call {written}: it shrinks {x} while {wn} is still used, and {wn} may refer into {x} (§9.6)"));
                    }
                }
            }
        }
    }

    /// The `excl` lend of argument `i` (node `n`, rooted at `roots`) beside
    /// another argument holding references into its storage.
    pub fn holder_beside_lend(
        &mut self,
        c: NodeId,
        nodes: &[NodeId],
        vals: &[Val],
        (i, n): (usize, NodeId),
        roots: &std::collections::HashSet<VarDefId>,
    ) {
        // An argument holding references into the lent storage (a
        // holder, not a borrow of it) is a live borrow at the call.
        let holder = vals.iter().enumerate().find(|(j, vj)| {
            *j != i
                && vj.hasheld
                && vj
                    .held
                    .alts
                    .iter()
                    .any(|a| a.root.is_some_and(|r| roots.contains(&r)))
        });
        if let Some((j, vj)) = holder {
            // The lent path; or, lending one of several, the one the
            // holder may refer into.
            let lent = self.lent(n);
            let (verb, what) = if arg_path(self.ast, lent).is_some() {
                ("shrinks", self.expr_str(lent))
            } else {
                let r = vj
                    .held
                    .alts
                    .iter()
                    .filter_map(|a| a.root)
                    .find(|r| roots.contains(r));
                let shown = r.map_or_else(|| self.expr_str(lent), |r| self.var_display(r));
                (
                    if roots.len() > 1 {
                        "may shrink"
                    } else {
                        "shrinks"
                    },
                    shown,
                )
            };
            let v = vj
                .prov
                .alts
                .iter()
                .find_map(|a| a.root)
                .map(|r| self.ast.vardefs[r].name.clone())
                .unwrap_or_else(|| self.expr_str(nodes[j]));
            let callee = match &self.ast.nodes[c].kind {
                NodeKind::Call { callee, .. } => self.expr_str(*callee),
                _ => String::new(),
            };
            self.error(
                c,
                format!("cannot call {callee}: it {verb} {what} while {v} is still used, and {v} may refer into {what} (§9.6)"),
            );
        }
    }

    fn has_excl_marker(&self, mut n: NodeId) -> bool {
        while let NodeKind::Unary { expr, .. } = self.ast.nodes[n].kind {
            if self.ast.nodes[n].excl_at.is_some() {
                return true;
            }
            n = expr;
        }
        self.ast.nodes[n].excl_at.is_some()
    }
}

fn idents(ast: &Ast, n: NodeId, out: &mut Vec<String>) {
    if let NodeKind::Ident { name, ns } = &ast.nodes[n].kind
        && ns.is_empty()
        && !name.contains("::")
    {
        out.push(name.clone());
    }
    crate::clone::children(ast, n, |c| idents(ast, c, out));
}

/// The variables `n` shrinks by name (`x.pop()`, `x.clear()`), outside
/// nested functions and blocks.
fn shrinks_in(ast: &Ast, n: NodeId, out: &mut Vec<String>) {
    if let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name: m, .. } = &ast.nodes[*callee].kind
        && matches!(m.as_str(), "clear" | "pop" | "pop_n")
        && let NodeKind::Ident { name, ns } = &ast.nodes[*obj].kind
        && ns.is_empty()
        && !out.contains(name)
    {
        out.push(name.clone());
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return;
    }
    crate::clone::children(ast, n, |c| shrinks_in(ast, c, out));
}
