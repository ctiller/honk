//! The right a local declared `T&` holds (language §9.6, §9.7): what its
//! written type grants, through re-borrows, captures, narrowing and the
//! owned fields reached through it. Growing through it, or lending it to
//! what grows, needs `append`.

use std::collections::HashSet;

use super::state::TypeCheck;
use crate::ast::*;

/// Rights are capabilities: read, write, growth, and exclusive shrink.
const READ: u8 = 0;
const WRITE: u8 = 1;
const CONST_APPEND: u8 = 2;
const APPEND: u8 = 3;
const EXCL: u8 = 7;

/// An initializer expression and the result it supplies to this binding.
struct ReferenceSource {
    expression: NodeId,
    result: usize,
}

impl TypeCheck<'_> {
    /// The right of a reference type written `T&`, `append T&`, `excl T&`
    /// (or their optionals), if `t` is one.
    fn written_right(&self, t: TypeId) -> Option<u8> {
        let te = &self.ast.types[t];
        if !matches!(te.kind, TypeKind::Ref { .. } | TypeKind::Slice { .. }) {
            return None;
        }
        Some(if te.excl {
            EXCL
        } else if self.ast.surface.append_refs.contains(&t) {
            if te.cq { CONST_APPEND } else { APPEND }
        } else if te.cq {
            READ
        } else {
            WRITE
        })
    }

    fn local_reference_init(
        &self,
        vd: VarDefId,
    ) -> Option<(Option<TypeId>, Option<ReferenceSource>)> {
        let n = &self.ast.nodes[self.ast.vardefs[vd].decl?];
        let i = n.defs.iter().position(|&d| d == vd)?;
        let NodeKind::VarDecl { ty, inits, .. } = &n.kind else {
            return None;
        };
        let (initializer, result) = if inits.len() == 1 && n.defs.len() > 1 {
            (0, i)
        } else {
            (i, 0)
        };
        Some((
            *ty,
            inits
                .get(initializer)
                .map(|&expression| ReferenceSource { expression, result }),
        ))
    }

    fn source_right(&self, source: ReferenceSource, seen: &mut HashSet<NodeId>) -> Option<u8> {
        let expression = self.lent(source.expression);
        if matches!(self.ast.nodes[expression].kind, NodeKind::Call { .. }) {
            self.result_right(expression, source.result)
        } else {
            self.local_right_at(expression, seen)
        }
    }

    fn branch_rights(
        &self,
        expressions: impl Iterator<Item = NodeId>,
        seen: &HashSet<NodeId>,
    ) -> Option<u8> {
        expressions
            .filter_map(|n| self.local_right_at(n, &mut seen.clone()))
            .reduce(|a, b| a & b)
    }

    /// Local references without an explicit right inherit their source's
    /// right capped at append. Stored reference fields and elements keep
    /// their declared right; parameter rights are checked at their calls.
    pub fn local_right(&self, x: NodeId) -> Option<u8> {
        self.local_right_at(x, &mut HashSet::new())
    }

    fn local_right_at(&self, x: NodeId, seen: &mut HashSet<NodeId>) -> Option<u8> {
        let x = self.lent(x);
        if !seen.insert(x) {
            return None;
        }
        match &self.ast.nodes[x].kind {
            NodeKind::Dot { obj, name, .. } => {
                let mut t = self.ast.nodes[*obj].expr_type?;
                if self.ast.types[t].cq {
                    return Some(READ);
                }
                if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
                    t = sub;
                }
                if let TypeKind::Struct { st, .. } = self.ast.types[t].kind
                    && let Some(t) = self.ast.structs[st]
                        .fields
                        .iter()
                        .find(|f| f.name == *name)
                        .and_then(|f| f.ty)
                    && let Some(right) = self.written_right(t)
                {
                    return Some(right & APPEND);
                }
                self.local_right_at(*obj, seen)
            }
            NodeKind::Index { obj, .. } => {
                let mut t = self.ast.nodes[*obj].expr_type?;
                if self.ast.types[t].cq {
                    return Some(READ);
                }
                if let TypeKind::Ref { sub, .. } = self.ast.types[t].kind {
                    t = sub;
                }
                if let TypeKind::Array { sub, .. } | TypeKind::Slice { sub } =
                    self.ast.types[t].kind
                    && let Some(right) = self.written_right(sub)
                {
                    return Some(right & APPEND);
                }
                self.local_right_at(*obj, seen)
            }
            NodeKind::Call { .. } => self.result_right(x, 0),
            NodeKind::SliceExpr { .. } => self.ast.nodes[x]
                .expr_type
                .and_then(|t| self.written_right(t)),
            NodeKind::Block { tail: Some(t), .. } => self.local_right_at(*t, seen),
            NodeKind::IfExpr {
                then_b,
                else_b: Some(e),
                ..
            } => self.branch_rights([*then_b, *e].into_iter(), seen),
            NodeKind::MatchExpr { arms, .. } => {
                self.branch_rights(arms.iter().filter_map(|a| a.body), seen)
            }
            NodeKind::Ident { .. } => {
                let vd = self.ast.nodes[x].vdef?;
                let d = &self.ast.vardefs[vd];
                let t = d.ty?;
                if d.is_global && !d.is_var {
                    return Some(READ);
                }
                if !matches!(
                    self.ast.types[t].kind,
                    TypeKind::Ref { .. } | TypeKind::Slice { .. }
                ) {
                    return Some(if self.ast.types[t].cq { READ } else { APPEND });
                }
                if d.is_param {
                    if let Some(spec) = d.owner_spec {
                        let sp = &self.ast.fnspecs[spec];
                        if let Some(i) = sp.params.iter().position(|&p| p == vd) {
                            let written =
                                self.ast.functions[sp.sf].params.get(i).and_then(|p| p.ty);
                            if let Some(t) = written
                                && (self.ast.types[t].cq
                                    || self.ast.types[t].excl
                                    || self.ast.surface.append_refs.contains(&t))
                            {
                                return self.written_right(t);
                            }
                            return sp.arg_rights.get(i).copied();
                        }
                    }
                    return self.written_right(t);
                }
                let (written, init) = self.local_reference_init(vd)?;
                if let Some(t) = written
                    && (self.ast.types[t].cq
                        || self.ast.types[t].excl
                        || self.ast.surface.append_refs.contains(&t))
                {
                    return self.written_right(t);
                }
                init.and_then(|source| self.source_right(source, seen))
                    .map(|r| r.min(APPEND))
                    .or(written.map(|_| WRITE))
            }
            _ => None,
        }
    }

    /// Rebinding preserves an explicitly declared growth right.
    pub fn check_reference_rebind_right(&mut self, lhs: NodeId, rhs: NodeId) {
        let right = self.ast.nodes[lhs]
            .vdef
            .and_then(|vd| self.local_reference_init(vd))
            .and_then(|(t, _)| t)
            .and_then(|t| self.written_right(t));
        if let Some(right) = right {
            self.check_lend_right(rhs, right & APPEND);
        }
    }

    /// Growing through a local declared without `append` (§9.6): reported
    /// at the name the receiver ends in.
    pub fn check_local_grow_right(&mut self, recv: NodeId) {
        let recv = self.lent(recv);
        if self.local_right(recv).is_none_or(|r| r & CONST_APPEND != 0) {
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
        if need & CONST_APPEND == 0 || self.local_right(arg).is_none_or(|r| r & need == need) {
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
        if let Some(right) = right {
            self.check_lend_right(init, right & APPEND);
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

    /// Explicit parameter rights are obligations; unqualified parameters
    /// specialize to the argument's right, capped at append.
    pub fn check_lend_rights(&mut self, nodes: &[NodeId], params: &[TypeId], sf: Option<FnId>) {
        for (i, (&n, &pt)) in nodes.iter().zip(params).enumerate() {
            let written = sf
                .and_then(|sf| self.ast.functions[sf].params.get(i))
                .and_then(|p| p.ty)
                .unwrap_or(pt);
            if let Some(right) = self.written_right(written) {
                self.check_lend_right(n, right & APPEND);
            }
        }
    }

    pub fn call_arg_rights(
        &self,
        sf: FnId,
        params: &[TypeId],
        nodes: &[Option<NodeId>],
    ) -> Vec<u8> {
        params
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                if self.written_right(t).is_none() {
                    return READ;
                }
                let written = self.ast.functions[sf]
                    .params
                    .get(i)
                    .and_then(|p| p.ty)
                    .unwrap_or(t);
                if self.ast.functions[sf].is_extern
                    || self.ast.types[written].cq
                    || self.ast.types[written].excl
                    || self.ast.surface.append_refs.contains(&written)
                {
                    return self.written_right(written).unwrap_or(READ);
                }
                let cap = if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                    WRITE
                } else {
                    APPEND
                };
                nodes
                    .get(i)
                    .and_then(|&n| n)
                    .and_then(|n| self.local_right(n))
                    .unwrap_or(cap)
                    & cap
            })
            .collect()
    }

    /// Results inherit the rights of all returned expressions (§9.7).
    fn result_right(&self, x: NodeId, result: usize) -> Option<u8> {
        let spec = self.ast.nodes[x].call_info.as_ref()?.spec?;
        let sp = &self.ast.fnspecs[spec];
        let func = &self.ast.functions[sp.sf];
        if let Some(&t) = func.rets.get(result)
            && (func.is_extern
                || self.ast.types[t].cq
                || self.ast.types[t].excl
                || self.ast.surface.append_refs.contains(&t))
        {
            return self.written_right(t);
        }
        // Recursive calls read the completed previous round. Start at the
        // lattice top; return checking removes rights until cycle equality.
        Some(
            self.record_of(spec)
                .and_then(|r| r.ret_roots.get(result))
                .map_or(APPEND, |r| r.right),
        )
    }
}
