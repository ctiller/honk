use crate::ast::*;
use crate::token::ArrayKind;

use super::state::*;

impl TypeCheck<'_> {
    pub(super) fn array_branch_constructs(&mut self, v: &Val) -> bool {
        v.fresharray
            || v.ty.is_some_and(|t| {
                self.ast.types[t].is_array_kind(ArrayKind::Fixed)
                    && self.class_of(t) == SizeClass::Fixed
            })
    }

    /// Keep owned array construction provisional across every sibling join.
    pub(super) fn array_construction_context(
        &mut self,
        a: &Val,
        b: &Val,
        at: NodeId,
    ) -> Option<TypeId> {
        if (a.joinslice && !a.joinhasslice) || (b.joinslice && !b.joinhasslice) {
            return None;
        }
        let ae = self.is_untyped_empty_array(a.ty);
        let be = self.is_untyped_empty_array(b.ty);
        if !ae
            && !be
            && !a.emptybranches
            && !b.emptybranches
            && !(self.array_branch_constructs(a) && self.array_branch_constructs(b))
        {
            return None;
        }
        let (atyp, btyp) = (a.ty?, b.ty?);
        if ae != be {
            let t = if ae { btyp } else { atyp };
            return match self.ast.types[t].kind.clone() {
                TypeKind::Array {
                    sub,
                    akind: ArrayKind::Fixed,
                    ..
                } if self.array_size(t) != 0 => {
                    Some(
                        self.ast
                            .array_of(sub, ArrayKind::Var, self.ast.nodes[at].line, 0),
                    )
                }
                TypeKind::Array { .. } | TypeKind::Slice { .. } => Some(t),
                _ => None,
            };
        }
        let (
            TypeKind::Array {
                sub: asub,
                akind: ak,
                ..
            },
            TypeKind::Array {
                sub: bsub,
                akind: bk,
                ..
            },
        ) = (
            self.ast.types[atyp].kind.clone(),
            self.ast.types[btyp].kind.clone(),
        )
        else {
            return None;
        };
        if !self.type_eq(asub, bsub) {
            return None;
        }
        if self.type_eq(atyp, btyp) {
            return Some(atyp);
        }
        match (ak, bk) {
            (ArrayKind::Fixed, ArrayKind::Fixed) => {
                Some(
                    self.ast
                        .array_of(asub, ArrayKind::Var, self.ast.nodes[at].line, 0),
                )
            }
            (ArrayKind::Fixed, _) => Some(btyp),
            (_, ArrayKind::Fixed) => Some(atyp),
            _ => None,
        }
    }

    /// Context for fresh arrays, unresolved empty branches, and defaulted calls.
    pub(super) fn sibling_context(&self, x: NodeId, v: &Val) -> Option<TypeId> {
        let joined = v.ty;
        if v.fresharray && !self.is_untyped_empty_array(joined) {
            return joined;
        }
        let mut tails = Vec::new();
        self.branch_tails(x, &mut tails);
        if tails
            .iter()
            .any(|&t| self.is_untyped_empty_array(self.ast.nodes[t].expr_type))
            && joined.is_some_and(|t| !self.is_untyped_empty_array(Some(t)))
        {
            return joined;
        }
        let defaulted = |n: NodeId| self.defaulted_calls.contains(&n);
        if !tails.iter().any(|&t| defaulted(t)) {
            return None;
        }
        tails.into_iter().filter(|&t| !defaulted(t)).find_map(|t| {
            let ty = self.ast.nodes[t].expr_type?;
            let ty = self.ast.types[ty].ref_sub().unwrap_or(ty);
            (!matches!(self.ast.types[ty].kind, TypeKind::Void)).then_some(ty)
        })
    }

    fn branch_tails(&self, x: NodeId, out: &mut Vec<NodeId>) {
        match &self.ast.nodes[x].kind {
            NodeKind::IfExpr { then_b, else_b, .. } => {
                self.branch_tails(*then_b, out);
                if let Some(e) = else_b {
                    self.branch_tails(*e, out);
                }
            }
            NodeKind::MatchExpr { arms, .. } => {
                for b in arms.iter().filter_map(|a| a.body) {
                    self.branch_tails(b, out);
                }
            }
            NodeKind::EarlyBlock(body) => {
                self.branch_tails(*body, out);
                self.break_tails(x, out);
            }
            NodeKind::LoopExpr { .. } => self.break_tails(x, out),
            NodeKind::Block { tail: Some(t), .. } => self.branch_tails(*t, out),
            NodeKind::Block { .. } => {}
            _ => out.push(x),
        }
    }

    fn break_tails(&self, x: NodeId, out: &mut Vec<NodeId>) {
        for &br in &self.ast.nodes[x].breaks {
            if let NodeKind::Break(Some(value)) = self.ast.nodes[br].kind {
                self.branch_tails(value, out);
            }
        }
    }

    pub(super) fn check_empty_break_context(&mut self, x: NodeId, v: &Val) {
        if self.argpath == Some(x) || !self.is_untyped_empty_array(v.ty) {
            return;
        }
        for br in self.ast.nodes[x].breaks.clone() {
            if let NodeKind::Break(Some(value)) = self.ast.nodes[br].kind {
                self.error(value, "cannot infer array element type");
            }
        }
    }

    /// What each named variable holds at a branch's entry: a branch not
    /// reached from an earlier one starts from it, not from what that one
    /// stored (language §5.1 "along all paths", §9.2 "on every return
    /// path").
    pub(super) fn save_contents(&mut self) -> Vec<(VarDefId, Roots)> {
        let mut out = Vec::new();
        let top = self.frames.len() as isize - 1;
        let spec = self.cur_real_frame().spec;
        self.each_named_var(top, spec, |tc, i| {
            let v = tc.vars[i];
            out.push((v, tc.ast.vardefs[v].contents.clone()));
        });
        out
    }

    pub(super) fn restore_contents(&mut self, saved: &[(VarDefId, Roots)]) {
        for (v, c) in saved {
            self.ast.vardefs[*v].contents = c.clone();
        }
    }

    /// After the branches of an if or match: what any of them stored is
    /// held. `acc` gathers the branches' contents, those of `saved`'s
    /// variables.
    pub(super) fn gather_contents(
        &self,
        acc: &mut Vec<(VarDefId, Roots)>,
        saved: &[(VarDefId, Roots)],
    ) {
        if acc.is_empty() {
            acc.extend(
                saved
                    .iter()
                    .map(|(v, _)| (*v, self.ast.vardefs[*v].contents.clone())),
            );
            return;
        }
        for (v, c) in acc.iter_mut() {
            c.add_roots(&self.ast.vardefs[*v].contents);
        }
    }
}
