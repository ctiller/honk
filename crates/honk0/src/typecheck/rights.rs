//! Borrow rights (language §9.6, §9.7): the checks honk0 makes of the
//! rights model so far.

use std::collections::HashSet;

use super::state::TypeCheck;
use crate::ast::*;

impl TypeCheck<'_> {
    /// The `excl` keyword of a lend `excl e`, if argument node `n` is one.
    fn excl_lend_at(&self, mut n: NodeId) -> Option<crate::diag::Line> {
        // An argument passed by reference is wrapped in an implicit `&`.
        while let NodeKind::Unary {
            op: crate::token::TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            if self.ast.nodes[n].excl_at.is_some() {
                break;
            }
            n = expr;
        }
        if let Some(l) = self.ast.nodes[n]
            .excl_at
            .or(self.ast.nodes[crate::clone::origin_of(self.ast, n)].excl_at)
        {
            return Some(l);
        }
        // `if c { excl a } else { excl b }`: each branch lends excl.
        match &self.ast.nodes[n].kind {
            NodeKind::IfExpr {
                then_b,
                else_b: Some(e),
                ..
            } => {
                let (t, e) = (*then_b, *e);
                let l = self.excl_lend_at(t)?;
                self.excl_lend_at(e).map(|_| l)
            }
            NodeKind::Block {
                tail: Some(t),
                stmts,
                ..
            } if stmts.is_empty() => self.excl_lend_at(*t),
            _ => None,
        }
    }

    pub fn lent(&self, mut n: NodeId) -> NodeId {
        while let NodeKind::Unary {
            op: crate::token::TType::BitAnd,
            expr,
        } = self.ast.nodes[n].kind
        {
            n = expr;
        }
        n
    }

    /// At an `excl` lend, no other argument of the call may borrow storage
    /// rooted where the lent one is (§9.6): `f(excl a, a)`, or `f(excl b, r)`
    /// for `r` referring into `b`.
    pub fn check_excl_lends(
        &mut self,
        c: NodeId,
        nodes: &[NodeId],
        vals: &[Val],
        params: &[TypeId],
    ) {
        self.check_capture_lends(c, nodes, vals);
        self.captured_holder_lends(c, nodes, vals);
        self.block_shrink_lends(c, nodes);
        for (i, &n) in nodes.iter().enumerate() {
            let Some(at) = self.excl_lend_at(n) else {
                continue;
            };
            let Some(vi) = vals.get(i) else {
                continue;
            };
            let roots: HashSet<VarDefId> = vi.prov.alts.iter().filter_map(|a| a.root).collect();
            if roots.is_empty() {
                continue;
            }
            // A literal built at the call around a view of the lent
            // variable lends it too.
            let lent_name = match &self.ast.nodes[self.lent(n)].kind {
                NodeKind::Ident { name, .. } => Some(name.clone()),
                _ => None,
            };
            let vals_held: Vec<bool> = nodes
                .iter()
                .enumerate()
                .map(|(j, &m)| {
                    j != i
                        && matches!(
                            self.ast.nodes[m].kind,
                            NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. }
                        )
                        && lent_name
                            .as_ref()
                            .is_some_and(|x| literal_views(self.ast, m, x))
                })
                .collect();
            let lent_root = root_ident(self.ast, self.lent(n));
            // Inside a function, an `excl` parameter's target is disjoint
            // from what its other parameters reach (§9.6).
            let excl_param_root = lent_root.as_ref().is_some_and(|x| self.is_excl_param(x));
            let clash = vals.iter().enumerate().any(|(j, vj)| {
                let other_root = nodes
                    .get(j)
                    .and_then(|&m| root_ident(self.ast, self.lent(m)));
                if excl_param_root
                    && other_root
                        .as_ref()
                        .is_some_and(|y| Some(y) != lent_root.as_ref() && self.is_param_name(y))
                {
                    return false;
                }
                // A reference passed through the lent path borrows it.
                let through = params
                    .get(j)
                    .is_some_and(|&pt| self.ast.types[pt].is_ref_or_slice())
                    && arg_path(self.ast, self.lent(n))
                        .zip(nodes.get(j).and_then(|&m| arg_path(self.ast, self.lent(m))))
                        .is_some_and(|(p, q)| q.len() > p.len() && q[..p.len()] == p[..]);
                j != i
                    && (vals_held[j]
                        || through
                        || vj
                            .prov
                            .alts
                            .iter()
                            .any(|a| a.root.is_some_and(|r| roots.contains(&r))))
            });
            if clash {
                let what = self.expr_str(self.lent(n));
                self.error_line(
                    at,
                    format!(
                        "cannot lend {what} exclusively: it is also lent to another argument (§9.6)"
                    ),
                );
            }
            self.holder_beside_lend(c, nodes, vals, (i, n), &roots);
        }
    }

    /// A callee that shrinks one parameter while another is live is judged
    /// on its arguments (§9.6): when the live argument is a literal or a
    /// slice of a call's result, whose contents nothing records, the call
    /// fails at the `excl` lend of the shrunk one, whatever the callee does.
    pub fn report_param_overlap(
        &mut self,
        call: NodeId,
        spec: FnSpecId,
        (shrunk, live): (Option<VarDefId>, Option<VarDefId>),
    ) {
        let NodeKind::Call { args, .. } = &self.ast.nodes[call].kind else {
            return;
        };
        let args = args.clone();
        let params = self.ast.fnspecs[spec].params.clone();
        let index = |tc: &Self, v: Option<VarDefId>| {
            params.iter().position(|&p| {
                v.is_some() && tc.ast.vardefs[p].ref_prov.roots.root(&tc.ast.vardefs) == v
            })
        };
        let (Some(sp), Some(lp)) = (index(self, shrunk), index(self, live)) else {
            return;
        };
        let (Some(&shrunk_arg), Some(&live_arg)) = (args.get(sp), args.get(lp)) else {
            return;
        };
        let unrecorded = match &self.ast.nodes[self.lent(live_arg)].kind {
            NodeKind::ArrayLit { .. } | NodeKind::Call { .. } => true,
            NodeKind::SliceExpr { obj, .. } => {
                matches!(self.ast.nodes[*obj].kind, NodeKind::Call { .. })
            }
            _ => false,
        };
        if let (true, Some(at)) = (unrecorded, self.excl_lend_at(shrunk_arg)) {
            let what = self.expr_str(self.lent(shrunk_arg));
            self.error_line(
                at,
                format!(
                    "cannot lend {what} exclusively: it is also lent to another argument (§9.6)"
                ),
            );
        }
    }

    /// A shrink through a reference needs it declared `excl` (§9.6, §9.7):
    /// `xs.pop()` for a parameter or reference variable `xs: T[>..]&`.
    pub fn check_shrink_right(&mut self, c: NodeId, recv: NodeId) {
        self.shrink_right(Err(c), recv, "shrinking");
    }

    /// Lending `recv` on with `excl`, reported at `at`, needs the right too.
    pub fn check_shrink_right_at(&mut self, at: crate::diag::Line, recv: NodeId) {
        self.shrink_right(Ok(at), recv, "lending");
    }

    fn shrink_right(&mut self, at: Result<crate::diag::Line, NodeId>, recv: NodeId, verb: &str) {
        let recv = self.lent(recv);
        // A field path reached through a reference without excl: that
        // reference grants at most append, whatever the field's right
        // (§9.6, §9.7).
        if matches!(self.ast.nodes[recv].kind, NodeKind::Dot { .. }) {
            let mut b = recv;
            while let NodeKind::Dot { obj, .. } = self.ast.nodes[b].kind {
                b = obj;
            }
            let through = self.ast.nodes[b].vdef.is_some_and(|v| {
                let d = &self.ast.vardefs[v];
                d.is_param
                    && d.ty.is_some_and(|t| {
                        matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                            && !self.ast.types[t].excl
                    })
            });
            if through {
                let name = self.expr_str(recv);
                let msg = if verb == "lending" {
                    format!("lending {name} exclusively needs the excl right (§9.6)")
                } else {
                    format!("shrinking {name} needs the excl right (§9.6)")
                };
                match at {
                    Ok(l) => self.error_line(l, msg),
                    Err(c) => self.error(c, msg),
                }
            }
            return;
        }
        let NodeKind::Ident { name, .. } = &self.ast.nodes[recv].kind else {
            return;
        };
        let Some(vd) = self.ast.nodes[recv].vdef else {
            return;
        };
        // A reference variable takes its initializer's right (§9.7), which
        // honk0 tracks only where its type is written.
        if !self.ast.vardefs[vd].is_param && !self.written_ref_local(vd) {
            return;
        }
        let Some(t) = self.ast.vardefs[vd].ty else {
            return;
        };
        if matches!(self.ast.types[t].kind, TypeKind::Ref { .. }) && !self.ast.types[t].excl {
            let name = name.clone();
            let msg = if verb == "lending" {
                format!("lending {name} exclusively needs the excl right (§9.6)")
            } else {
                format!("shrinking {name} needs the excl right (§9.6)")
            };
            match at {
                Ok(l) => self.error_line(l, msg),
                Err(c) => self.error(c, msg),
            }
        }
    }

    /// An argument lent to an `excl` parameter is written `excl e`, and
    /// only such a parameter takes one (§9.6); a method receiver lends
    /// without the marker.
    pub fn check_lend_markers(&mut self, c: NodeId, nodes: &[NodeId], params: &[TypeId]) {
        let method = match &self.ast.nodes[c].kind {
            NodeKind::Call { callee, .. } => {
                matches!(self.ast.nodes[*callee].kind, NodeKind::Dot { .. })
            }
            _ => false,
        };
        for (i, (&n, &pt)) in nodes.iter().zip(params).enumerate() {
            if method && i == 0 {
                continue;
            }
            let excl_param =
                self.ast.types[pt].excl && matches!(self.ast.types[pt].kind, TypeKind::Ref { .. });
            // A call whose result is declared `excl` grants it unmarked.
            let excl_result = matches!(self.ast.nodes[n].kind, NodeKind::Call { .. })
                && self.ast.nodes[n]
                    .expr_type
                    .is_some_and(|t| self.ast.types[t].excl);
            let marked = self.excl_lend_at(n);
            let lent = marked.is_some() || (excl_param && excl_result);
            if excl_param == lent {
                // Lending a parameter on with excl needs that right (§9.6).
                if let Some(at) = marked {
                    self.check_shrink_right_at(at, n);
                }
                continue;
            }
            let arg = self.lent(n);
            let what = self.expr_str(arg);
            if excl_param {
                self.error(
                    arg,
                    format!("lending {what} to an excl parameter needs excl (§9.6)"),
                );
            } else {
                // At the `excl` written.
                let msg = format!("excl lend of {what} to a destination without excl (§9.6)");
                match marked {
                    Some(at) => self.error_line(at, msg),
                    None => self.error(arg, msg),
                }
            }
        }
    }

    /// Growing through a field declared `T&` (write, not append) needs the
    /// append right (§9.6, §9.7).
    pub fn check_grow_right(&mut self, recv: NodeId) {
        let recv = self.lent(recv);
        let NodeKind::Dot { obj, name, .. } = &self.ast.nodes[recv].kind else {
            return;
        };
        let (obj, name) = (*obj, name.clone());
        let Some(mut t) = self.ast.nodes[obj].expr_type else {
            return;
        };
        if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
            t = sub;
        }
        let TypeKind::Struct { st, .. } = self.ast.types[t].kind else {
            return;
        };
        let Some(ft) = self.ast.structs[st]
            .fields
            .iter()
            .find(|f| f.name == name)
            .and_then(|f| f.ty)
        else {
            return;
        };
        let te = &self.ast.types[ft];
        if matches!(te.kind, TypeKind::Ref { .. })
            && !te.excl
            && !self.ast.surface.append_refs.contains(&ft)
        {
            let l = self.ast.nodes[obj].line;
            let at = crate::diag::Line {
                col: l.col + self.expr_str(obj).len() + 1,
                ..l
            };
            self.error_line(at, format!("growing {name} needs the append right (§9.6)"));
        }
    }

    /// Whether local reference `vd` holds less than excl where honk0 can
    /// tell: its type is written, or its initializer is a call, which
    /// grants excl only if its result is declared so (§9.6).
    fn written_ref_local(&self, vd: VarDefId) -> bool {
        let d = &self.ast.vardefs[vd];
        self.ast.nodes.iter().any(|n| {
            let NodeKind::VarDecl {
                names, ty, inits, ..
            } = &n.kind
            else {
                return false;
            };
            if !names.contains(&d.name)
                || n.line.file_idx != d.line.file_idx
                || n.line.line != d.line.line
            {
                return false;
            }
            ty.is_some()
                || inits.first().is_some_and(|&i| {
                    // A call's result, or a reference stored in an element or
                    // field: it grants what its type declares.
                    let stored = match self.ast.nodes[i].kind {
                        NodeKind::Call { .. } => true,
                        NodeKind::Index { .. } | NodeKind::Dot { .. } => {
                            self.ast.nodes[i].expr_type.is_some_and(|t| {
                                matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
                            })
                        }
                        _ => false,
                    };
                    stored
                        && self.ast.nodes[i].excl_at.is_none()
                        && !self.ast.nodes[i]
                            .expr_type
                            .is_some_and(|t| self.ast.types[t].excl)
                })
        })
    }

    /// A reference to a whole array is a borrow of it though it refers into
    /// no element (§9.6, §5.1): a shrink of the array made through anything
    /// else conflicts with it while it is live.
    pub fn check_whole_borrows(&mut self, c: NodeId, recv: NodeId, op: &str) {
        let recv = self.lent(recv);
        let NodeKind::Ident { name, ns } = self.ast.nodes[recv].kind.clone() else {
            return;
        };
        let Some(arr) = self.lookup_var(&name, &ns, None) else {
            return;
        };
        if self.ast.vardefs[arr]
            .ty
            .is_none_or(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
        {
            return;
        }
        let mut hit = None;
        self.shrink_scan_vars(|tc, v| {
            if hit.is_some() || v == arr {
                return;
            }
            let Some(t) = tc.ast.vardefs[v].ty else {
                return;
            };
            let TypeKind::Ref { sub, .. } = tc.ast.types[t].kind else {
                return;
            };
            if !matches!(tc.ast.types[sub].kind, TypeKind::Array { .. }) {
                return;
            }
            let roots = &tc.ast.vardefs[v].ref_prov.roots;
            if roots.exact() && roots.root(&tc.ast.vardefs) == Some(arr) && tc.used_after(v) {
                hit = Some(v);
            }
        });
        if let Some(v) = hit {
            let (vn, an) = (
                self.ast.vardefs[v].name.clone(),
                self.ast.vardefs[arr].name.clone(),
            );
            self.error(
                c,
                format!(
                    "cannot {op} {an} while {vn} is still used: {vn} is a borrow of {an} (§9.6)"
                ),
            );
        }
    }

    /// A nested function's or block literal's captures are lent at each
    /// call beside its arguments (§9.6, §9.7): one lent exclusively may not
    /// also be passed, nor passed exclusively while the callee captures it.
    fn check_capture_lends(&mut self, c: NodeId, nodes: &[NodeId], vals: &[Val]) {
        let NodeKind::Call {
            callee, trailing, ..
        } = self.ast.nodes[c].kind.clone()
        else {
            return;
        };
        let names_of = |tc: &Self, v: &Val| -> Vec<String> {
            v.prov
                .alts
                .iter()
                .filter_map(|a| a.root)
                .map(|r| tc.ast.vardefs[r].name.clone())
                .collect()
        };
        // `f(excl x)` where nested f captures x.
        if let NodeKind::Ident { name, ns } = &self.ast.nodes[callee].kind
            && ns.is_empty()
            && let Some(&(_, f)) = self
                .localfns
                .iter()
                .rev()
                .find(|(_, f)| self.ast.functions[*f].name == *name)
            && let Some(body) = self.ast.functions[f].body
        {
            for (i, &n) in nodes.iter().enumerate() {
                let (Some(at), Some(v)) = (self.excl_lend_at(n), vals.get(i)) else {
                    continue;
                };
                let params: Vec<String> = self.ast.functions[f]
                    .params
                    .iter()
                    .map(|p| p.name.clone())
                    .collect();
                let captured = names_of(self, v).into_iter().any(|x| {
                    !params.contains(&x) && self.mentions_name(body, &x, &mut Default::default())
                });
                if captured {
                    let what = self.expr_str(self.lent(n));
                    self.error_line(at, format!("cannot lend {what} exclusively: it is also lent to another argument (§9.6)"));
                }
            }
        }
        // `apply(x) { ... excl x ... }`.
        let blocks: Vec<NodeId> = trailing
            .into_iter()
            .chain(nodes.iter().copied())
            .filter(|&n| matches!(self.ast.nodes[n].kind, NodeKind::FunVal { .. }))
            .collect();
        // The callee's parameter names, for the freezing message.
        let pnames: Vec<String> = match &self.ast.nodes[callee].kind {
            NodeKind::Ident { name, ns } => {
                let (leaf, q_ns, _) = split_name(name, ns);
                self.ast
                    .find_ns(q_ns)
                    .and_then(|t| t.function_map.get(leaf))
                    .and_then(|fs| fs.first())
                    .map(|&f| {
                        self.ast.functions[f]
                            .params
                            .iter()
                            .map(|p| p.name.clone())
                            .collect()
                    })
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };
        for fv in blocks.clone() {
            let NodeKind::FunVal { body, .. } = self.ast.nodes[fv].kind else {
                continue;
            };
            // While an argument is lent `excl`, the block the call runs may
            // not name it (§9.6).
            for (i, &n) in nodes.iter().enumerate() {
                if self.excl_lend_at(n).is_none() {
                    continue;
                }
                let lent = self.lent(n);
                let NodeKind::Ident { name: x, .. } = &self.ast.nodes[lent].kind else {
                    continue;
                };
                if let Some(use_at) = first_naming(self.ast, body, x)
                    && let Some(p) = pnames.get(i)
                {
                    let x = x.clone();
                    self.error_line(
                        use_at,
                        format!("cannot use {x}: it is lent exclusively to {p} (§9.6)"),
                    );
                }
            }
        }
        for fv in blocks {
            let NodeKind::FunVal { body, .. } = self.ast.nodes[fv].kind else {
                continue;
            };
            let all: Vec<String> = nodes
                .iter()
                .zip(vals)
                .filter(|(n, _)| **n != fv)
                .flat_map(|(_, v)| names_of(self, v))
                .collect();
            // The block lends its captures where it is passed: an `excl`
            // lend or a shrink beside any argument into the variable, an
            // element's reference included (§5.2, §9.6).
            let hit = first_excl_lend(self.ast, body, &all, false)
                .or_else(|| first_excl_lend(self.ast, body, &all, true));
            if let Some((_, x)) = hit {
                let at = self.ast.nodes[fv].line;
                self.error_line(
                    at,
                    format!(
                        "cannot lend {x} exclusively: it is also lent to another argument (§9.6)"
                    ),
                );
            }
        }
    }
}

/// The first `excl x` in `n`, or shrink of `x` (which captures it
/// exclusively, §9.7), of a variable named in `names`.
fn first_excl_lend(
    ast: &Ast,
    n: NodeId,
    names: &[String],
    shrinks: bool,
) -> Option<(crate::diag::Line, String)> {
    if shrinks
        && let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name: m, .. } = &ast.nodes[*callee].kind
        && matches!(m.as_str(), "clear" | "pop" | "pop_n")
        && let NodeKind::Ident { name, .. } = &ast.nodes[*obj].kind
        && names.contains(name)
    {
        return Some((ast.nodes[n].line, name.clone()));
    }
    if !shrinks && let Some(at) = ast.nodes[n].excl_at {
        let mut m = n;
        while let NodeKind::Unary { expr, .. } = ast.nodes[m].kind {
            m = expr;
        }
        if let NodeKind::Ident { name, .. } = &ast.nodes[m].kind
            && names.contains(name)
        {
            return Some((at, name.clone()));
        }
    }
    let mut kids = Vec::new();
    crate::clone::children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| first_excl_lend(ast, c, names, shrinks))
}

/// Whether literal `n` has a field or element that is a view or reference
/// rooted at variable `x` (`x[..]`, `&x`, `x`).
fn literal_views(ast: &Ast, n: NodeId, x: &str) -> bool {
    let parts: Vec<NodeId> = match &ast.nodes[n].kind {
        NodeKind::StructLit { inits, .. } => inits.iter().map(|fi| fi.val).collect(),
        NodeKind::ArrayLit { elems, .. } => elems.clone(),
        _ => return false,
    };
    parts.into_iter().any(|p| match &ast.nodes[p].kind {
        NodeKind::SliceExpr { obj, .. } | NodeKind::Unary { expr: obj, .. } => {
            matches!(&ast.nodes[*obj].kind, NodeKind::Ident { name, .. } if name == x)
        }
        NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. } => literal_views(ast, p, x),
        _ => false,
    })
}

/// The variable a path expression starts at.
fn root_ident(ast: &Ast, n: NodeId) -> Option<String> {
    match &ast.nodes[n].kind {
        NodeKind::Ident { name, ns } if ns.is_empty() => Some(name.clone()),
        NodeKind::Dot { obj, .. }
        | NodeKind::Index { obj, .. }
        | NodeKind::SliceExpr { obj, .. }
        | NodeKind::Unary { expr: obj, .. } => root_ident(ast, *obj),
        _ => None,
    }
}

impl TypeCheck<'_> {
    /// Whether `name` is an `excl` reference parameter of the running function.
    fn is_excl_param(&self, name: &str) -> bool {
        self.cur_param(name).is_some_and(|p| {
            self.ast.vardefs[p].ty.is_some_and(|t| {
                self.ast.types[t].excl && matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
            })
        })
    }

    fn is_param_name(&self, name: &str) -> bool {
        self.cur_param(name).is_some()
    }

    fn cur_param(&self, name: &str) -> Option<VarDefId> {
        let spec = self.cur_real_frame().spec?;
        self.ast.fnspecs[spec]
            .params
            .iter()
            .copied()
            .find(|&p| self.ast.vardefs[p].name == name)
    }
}

/// An argument's storage path, elements collapsed (`tops[1].a[0]` as
/// `tops.a`), if it is one.
pub(super) fn arg_path(ast: &Ast, n: NodeId) -> Option<Vec<String>> {
    match &ast.nodes[n].kind {
        NodeKind::Ident { name, ns } if ns.is_empty() => Some(vec![name.clone()]),
        NodeKind::Dot { obj, name, .. } => {
            let mut p = arg_path(ast, *obj)?;
            p.push(name.clone());
            Some(p)
        }
        NodeKind::Index { obj, .. } => arg_path(ast, *obj),
        NodeKind::Unary { expr, .. } => arg_path(ast, *expr),
        _ => None,
    }
}

impl TypeCheck<'_> {
    /// An `excl` lend outside a call's arguments is an excl use of what it
    /// lends (§9.6): no other borrow of it may be used after it.
    pub fn excl_lend_conflicts(&mut self, n: NodeId, at: crate::diag::Line) {
        // A call's arguments are judged with the call.
        let parent = self
            .cur
            .nodepath
            .iter()
            .rev()
            .map(|e| e.node)
            .find(|&p| p != n);
        if parent.is_some_and(|p| matches!(self.ast.nodes[p].kind, NodeKind::Call { .. })) {
            return;
        }
        let mut m = n;
        while let NodeKind::Unary { expr, .. } = self.ast.nodes[m].kind {
            m = expr;
        }
        let NodeKind::Ident { name, ns } = self.ast.nodes[m].kind.clone() else {
            return;
        };
        let Some(x) = self.lookup_var(&name, &ns, None) else {
            return;
        };
        // Lending a reference lends its target.
        let target = self.ref_root_of(x);
        let mut hit = None;
        self.shrink_scan_vars(|tc, v| {
            if hit.is_some() || v == x || tc.ast.vardefs[v].ty.is_none() {
                return;
            }
            let t = tc.ast.vardefs[v].ty.unwrap();
            let into = if tc.ast.types[t].is_ref_or_slice() {
                tc.ast.vardefs[v]
                    .ref_prov
                    .roots
                    .alts
                    .iter()
                    .any(|a| a.root == Some(x) || (target.is_some() && a.root == target))
            } else if tc.holds_plain_ref(t) {
                let mut wl = crate::diag::Line::default();
                tc.holder_may_point_into((v, x), None, 0, Some(&mut wl), None, None)
            } else {
                false
            };
            if into && tc.used_after(v) {
                hit = Some(v);
            }
        });
        if let Some(v) = hit {
            let (vn, xn) = (
                self.ast.vardefs[v].name.clone(),
                self.ast.vardefs[x].name.clone(),
            );
            self.error_line(
                at,
                format!("cannot lend {xn} exclusively while {vn} is still used (§9.6)"),
            );
        }
    }
}

/// Where `n` first names variable `x`.
fn first_naming(ast: &Ast, n: NodeId, x: &str) -> Option<crate::diag::Line> {
    if let NodeKind::Ident { name, .. } = &ast.nodes[n].kind
        && name == x
    {
        return Some(ast.nodes[n].line);
    }
    let mut kids = Vec::new();
    crate::clone::children(ast, n, |c| kids.push(c));
    kids.into_iter().find_map(|c| first_naming(ast, c, x))
}
