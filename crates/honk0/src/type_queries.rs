use std::collections::HashSet;

use crate::ast::{ArrayKind, Ast, TypeId, TypeKind};

pub struct StableTypeGraph {
    pub known: HashSet<TypeId>,
}

impl Default for StableTypeGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl StableTypeGraph {
    pub fn new() -> Self {
        Self {
            known: HashSet::new(),
        }
    }

    pub fn ready(&mut self, ast: &Ast, t: Option<TypeId>) -> bool {
        let Some(tid) = t else { return false };
        if self.known.contains(&tid) {
            return true;
        }
        let mut seen = Vec::new();
        if !self.visit(ast, tid, &mut seen) {
            return false;
        }
        self.known.insert(tid);
        true
    }

    fn visit(&self, ast: &Ast, tid: TypeId, seen: &mut Vec<TypeId>) -> bool {
        if self.known.contains(&tid) || seen.contains(&tid) {
            return true;
        }
        seen.push(tid);

        match &ast.types[tid].kind {
            TypeKind::PrimInt(_)
            | TypeKind::PrimFloat { .. }
            | TypeKind::PrimBool
            | TypeKind::Void => true,
            TypeKind::Slice { sub } => self.visit(ast, *sub, seen),
            TypeKind::Ref {
                sub,
                pool_name,
                pool,
                ..
            } => (pool_name.is_empty() || pool.is_some()) && self.visit(ast, *sub, seen),
            TypeKind::Array {
                akind,
                sub,
                size_expr,
                size,
                ..
            } => {
                if *akind == ArrayKind::Grow && matches!(ast.types[*sub].kind, TypeKind::Void) {
                    return false;
                }
                if (*akind == ArrayKind::Fixed || size_expr.is_some()) && *size < 0 {
                    return false;
                }
                self.visit(ast, *sub, seen)
            }
            TypeKind::Struct { args, inst, .. } => {
                let Some(inst_id) = *inst else { return false };
                let inst = &ast.structinsts[inst_id];
                if !inst.validated || !args.iter().all(|&a| self.visit(ast, a, seen)) {
                    return false;
                }
                inst.ftypes
                    .iter()
                    .all(|opt_f| opt_f.is_none_or(|ft| self.visit(ast, ft, seen)))
            }
            TypeKind::Enum { args, inst, .. } => {
                let Some(inst_id) = *inst else { return false };
                let inst = &ast.enuminsts[inst_id];
                if !inst.validated || !args.iter().all(|&a| self.visit(ast, a, seen)) {
                    return false;
                }
                inst.vftypes.iter().all(|fs| {
                    fs.iter()
                        .all(|opt_f| opt_f.is_none_or(|ft| self.visit(ast, ft, seen)))
                })
            }
            TypeKind::Variant { adt, variant, .. } => {
                variant.is_some() && self.visit(ast, *adt, seen)
            }
            _ => false,
        }
    }
}
