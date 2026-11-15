//! The right a local declared `T&` holds (language §9.6, §9.7): what its
//! written type grants, through re-borrows, captures, narrowing and the
//! owned fields reached through it. Growing through it, or lending it to
//! what grows, needs `append`.

use super::state::TypeCheck;
use crate::ast::*;

/// The rights a reference grants, in order.
const WRITE: u8 = 0;
const APPEND: u8 = 2;
const EXCL: u8 = 3;

impl TypeCheck<'_> {
    /// The right of a reference type written `T&`, `append T&`, `excl T&`
    /// (or their optionals), if `t` is one.
    fn written_right(&self, t: TypeId) -> Option<u8> {
        let te = &self.ast.types[t];
        if !matches!(te.kind, TypeKind::Ref { .. }) {
            return None;
        }
        Some(if te.excl {
            EXCL
        } else if self.ast.surface.append_refs.contains(&t) {
            APPEND
        } else {
            WRITE
        })
    }

    /// The type a local's declaration writes, if it writes one.
    fn declared_type(&self, vd: VarDefId) -> Option<TypeId> {
        let d = &self.ast.vardefs[vd];
        self.ast.nodes.iter().find_map(|n| match &n.kind {
            NodeKind::VarDecl {
                names, ty: Some(t), ..
            } if names.contains(&d.name)
                && n.line.file_idx == d.line.file_idx
                && n.line.line == d.line.line =>
            {
                Some(*t)
            }
            _ => None,
        })
    }

    /// The right path `x` holds when it is a local declared with a
    /// reference type, a re-borrow of one, or an owned field reached
    /// through one; None for anything else (a parameter infers its own).
    pub fn local_right(&self, x: NodeId) -> Option<u8> {
        let x = self.lent(x);
        match &self.ast.nodes[x].kind {
            NodeKind::Dot { obj, .. } => {
                // (a reference field grants its own declaration's right)
                if self.ast.nodes[x].field_idx >= 0
                    && self.ast.nodes[x]
                        .expr_type
                        .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
                {
                    return None;
                }
                self.local_right(*obj)
            }
            NodeKind::Call { .. } => self.result_right(x),
            NodeKind::Ident { .. } => {
                let mut vd = self.ast.nodes[x].vdef?;
                for _ in 0..64 {
                    let d = &self.ast.vardefs[vd];
                    if d.is_param
                        || d.is_global
                        || self
                            .ast
                            .surface
                            .handler_params
                            .contains(&(d.line, d.name.clone()))
                    {
                        return None;
                    }
                    if !d
                        .ty
                        .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }))
                    {
                        return None;
                    }
                    if let Some(t) = self.declared_type(vd) {
                        return self.written_right(t);
                    }
                    vd = self.bound_to_ref_var(vd)?;
                }
                None
            }
            _ => None,
        }
    }

    /// Growing through a local declared without `append` (§9.6): reported
    /// at the name the receiver ends in.
    pub fn check_local_grow_right(&mut self, recv: NodeId) {
        let recv = self.lent(recv);
        if self.local_right(recv).is_none_or(|r| r >= APPEND) {
            return;
        }
        let (name, at) = match &self.ast.nodes[recv].kind {
            NodeKind::Dot { obj, name, .. } => {
                let l = self.ast.nodes[*obj].line;
                let at = crate::diag::Line {
                    col: l.col + self.expr_str(*obj).chars().count() + 1,
                    ..l
                };
                (name.clone(), at)
            }
            NodeKind::Ident { name, .. } => (name.clone(), self.ast.nodes[recv].line),
            NodeKind::Call { .. } => (self.expr_str(recv), self.ast.nodes[recv].line),
            _ => return,
        };
        self.error_line(at, format!("growing {name} needs the append right (§9.6)"));
    }

    /// Lending `arg` where `need` is wanted (§9.6, §9.7).
    pub fn check_lend_right(&mut self, arg: NodeId, need: u8) {
        let arg = self.lent(arg);
        if need < APPEND || self.local_right(arg).is_none_or(|r| r >= need) {
            return;
        }
        let what = self.expr_str(arg);
        let right = if need == EXCL { "excl" } else { "append" };
        self.error(
            arg,
            format!("lending {what} needs the {right} right (§9.6)"),
        );
    }

    /// A reference declared with type `t` bound to `init` (§9.6).
    pub fn check_rebind_right(&mut self, t: TypeId, init: NodeId) {
        let right = self.written_right(t);
        if right == Some(APPEND) {
            self.check_lend_right(init, APPEND);
        }
        // An excl lend to a destination declared without excl, where it is
        // made (§9.6).
        if right.is_some_and(|r| r < EXCL)
            && let Some(at) = self.excl_lend_at(init)
        {
            let what = self.expr_str(self.lent(init));
            self.error_line(
                at,
                format!("excl lend of {what} to a destination without excl (§9.6)"),
            );
        }
    }

    /// Each argument a call lends to a reference parameter declared
    /// `append`; or one written `T&`, which specializes to the right lent
    /// it (§9.7): a body growing it then needs append there.
    pub fn check_lend_rights(&mut self, nodes: &[NodeId], params: &[TypeId], sf: Option<FnId>) {
        for (i, (&n, &pt)) in nodes.iter().zip(params).enumerate() {
            match self.written_right(pt) {
                Some(APPEND) => self.check_lend_right(n, APPEND),
                Some(WRITE) if self.local_right(n) == Some(WRITE) => {
                    let pn = sf.and_then(|f| self.ast.functions[f].params.get(i));
                    let pn = pn.map(|p| p.name.clone());
                    if let (Some(f), Some(pn)) = (sf, pn)
                        && let Some((at, name)) = self.param_growth(f, &pn, 0)
                    {
                        self.error_line(
                            at,
                            format!("growing {name} needs the append right (§9.6)"),
                        );
                    }
                }
                _ => {}
            }
        }
    }

    /// Where function `f`'s body grows its parameter `pn`: directly, or
    /// through a function it passes it on to as one written `T&` (§9.7).
    fn param_growth(&self, f: FnId, pn: &str, depth: usize) -> Option<(crate::diag::Line, String)> {
        let body = self.ast.functions[f].body?;
        if depth > 8 {
            return None;
        }
        if let Some(at) = grows_at(self.ast, body, pn) {
            return Some((at, pn.to_string()));
        }
        let mut passed = Vec::new();
        passes_on(self.ast, body, pn, &mut passed);
        for (callee, i) in passed {
            let fs: Vec<FnId> = (0..self.ast.functions.len())
                .filter(|&g| {
                    self.ast.functions[g].name == callee && !self.ast.functions[g].is_extern
                })
                .collect();
            let [g] = fs[..] else {
                continue;
            };
            let Some(p) = self.ast.functions[g].params.get(i) else {
                continue;
            };
            if p.ty.and_then(|t| self.written_right(t)) != Some(WRITE) {
                continue;
            }
            let qn = p.name.clone();
            if let Some(hit) = self.param_growth(g, &qn, depth + 1) {
                return Some(hit);
            }
        }
        None
    }

    /// The right a call's result written `T&` grants: that of the
    /// argument whose parameter its body returns (§9.7).
    fn result_right(&self, x: NodeId) -> Option<u8> {
        let NodeKind::Call { args, .. } = &self.ast.nodes[x].kind else {
            return None;
        };
        let spec = self.ast.nodes[x].call_info.as_ref()?.spec?;
        let sf = self.ast.fnspecs[spec].sf;
        let func = &self.ast.functions[sf];
        if func.rets.len() != 1 || self.written_right(func.rets[0]) != Some(WRITE) {
            return None;
        }
        let tail = self.ast.tail_of(func.body?)?;
        let NodeKind::Ident { name, .. } = &self.ast.nodes[tail].kind else {
            return None;
        };
        let i = func.params.iter().position(|p| &p.name == name)?;
        self.local_right(*args.get(i)?)
    }
}

/// Where the body at `n` grows the variable named `name` directly (a
/// push, append, or growing resize of it): the variable as written.
fn grows_at(ast: &Ast, n: NodeId, name: &str) -> Option<crate::diag::Line> {
    if let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name: m, .. } = &ast.nodes[*callee].kind
        && (m == "push" || m == "append" || (m == "resize" && args.len() == 2))
        && matches!(&ast.nodes[*obj].kind, NodeKind::Ident { name: x, .. } if x == name)
    {
        return Some(ast.nodes[*obj].line);
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return None;
    }
    let mut found = None;
    crate::clone::children(ast, n, |c| {
        if found.is_none() {
            found = grows_at(ast, c, name);
        }
    });
    found
}

/// The calls in the body at `n` passing the variable named `name` as an
/// argument: by the callee's name and the argument's index.
fn passes_on(ast: &Ast, n: NodeId, name: &str, out: &mut Vec<(String, usize)>) {
    if let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind
        && let NodeKind::Ident { name: f, .. } = &ast.nodes[*callee].kind
    {
        for (i, &a) in args.iter().enumerate() {
            if matches!(&ast.nodes[a].kind, NodeKind::Ident { name: x, .. } if x == name) {
                out.push((f.clone(), i));
            }
        }
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    crate::clone::children(ast, n, |c| passes_on(ast, c, name, out));
}
