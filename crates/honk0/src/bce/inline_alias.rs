//! What an inlined call's body declares and binds, for judging writes
//! through its reference parameters.

use std::collections::BTreeSet;

use crate::ast::*;
use crate::bce::state::*;
use crate::clone::walk::children;
use crate::token::TType;

impl Bce<'_> {
    /// The variables an inlined body declares, argument bindings aside.
    pub fn inline_decls(&self, n: NodeId, out: &mut BTreeSet<VarDefId>) {
        if matches!(self.ast.nodes[n].kind, NodeKind::FnDecl(_)) {
            return;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::VarDecl { .. })
            && !self.ast.nodes[n].inline_arg
        {
            out.extend(self.ast.nodes[n].defs.iter().copied());
        }
        children(self.ast, n, |ch| self.inline_decls(ch, out));
    }
    /// An inlined call's reference parameter that is never reassigned
    /// points where its argument does, whatever the callee's own class
    /// said of it.
    pub fn alias_inlined_ref(&mut self, decl: NodeId, d: VarDefId) {
        let vd = &self.ast.vardefs[d];
        let NodeKind::VarDecl { inits, .. } = &self.ast.nodes[decl].kind else {
            return;
        };
        let is_ref = vd
            .ty
            .is_some_and(|t| matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
        if !self.ast.nodes[decl].inline_arg || !is_ref || vd.is_var || inits.len() != 1 {
            return;
        }
        let mut arg = inits[0];
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr,
        } = self.ast.nodes[arg].kind
        {
            arg = expr;
        }
        if let NodeKind::Ident { .. } = self.ast.nodes[arg].kind
            && let Some(x) = self.ast.nodes[arg].vdef
        {
            let r = self.ult_of_w(Some(x), false);
            self.alias_ult.insert(d, r);
        }
    }

    /// `ult_of` for a write's target, where an inlined reference parameter
    /// stands for the variable it was bound to.
    pub fn ult_of_w(&self, v: Option<VarDefId>, slot: bool) -> (UltKind, Option<VarDefId>) {
        match v.and_then(|v| self.alias_ult.get(&v)) {
            Some(&r) if !slot => r,
            _ => self.ult_of(v, slot),
        }
    }

    pub fn handed_apart(&self, p: &Place, v: Option<VarDefId>) -> bool {
        let handed_in = |uv: VarDefId| {
            self.own_classes.contains(&uv)
                || v.is_some_and(|v| {
                    self.inl_locals
                        .iter()
                        .any(|(roots, locals)| roots.contains(&uv) && locals.contains(&v))
                })
        };
        p.ult_kind == UltKind::Opaque
            && p.ult_v.is_some_and(handed_in)
            && self.owner_target(v).kind == TargetKind::Own
    }

    /// The value of an inlined call that only names a place, such as a
    /// capability member returning a variable: that place's expression.
    pub fn inlined_value(&self, n: NodeId) -> Option<NodeId> {
        let NodeKind::InlineBlock { body, .. } = self.ast.nodes[n].kind else {
            return None;
        };
        let NodeKind::Block {
            stmts,
            tail: Some(tail),
            ..
        } = &self.ast.nodes[body].kind
        else {
            return None;
        };
        let binds_only = stmts.iter().all(|&s| self.ast.nodes[s].inline_arg);
        let place = matches!(
            self.ast.nodes[*tail].kind,
            NodeKind::Ident { .. } | NodeKind::Dot { .. }
        );
        (binds_only && stmts.is_empty() && place).then_some(*tail)
    }

    /// Whether `v` is a reference declared `excl`.
    pub fn vars_excl_ref(&self, v: VarDefId) -> bool {
        self.ast.vardefs[v].ty.is_some_and(|t| {
            self.ast.types[t].excl && matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
        })
    }

    /// Whether a write through the place `r`, held `excl` and bound to known
    /// storage, reaches `p`: no other borrow aliases what an `excl`
    /// reference holds (§9.6), so only its own places and the storage it
    /// was bound to are written. None where that does not decide.
    pub fn excl_write_hits(&self, r: &Place, p: &Place) -> Option<bool> {
        let rv = r.root_v.filter(|&v| self.vars_excl_ref(v))?;
        let (UltKind::Owned, au) = self.ult_of_w(Some(rv), false) else {
            return None;
        };
        Some(p.root_v == Some(rv) || (p.ult_kind == UltKind::Owned && p.ult_v == au))
    }
}
