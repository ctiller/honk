//! Constant dimensions retain the scope where their type syntax was written.
use crate::ast::*;

use super::state::*;

impl TypeCheck<'_> {
    pub fn mark_global_constant_scopes(&mut self) {
        let mut roots = Vec::new();
        for n in self.ast.topdecls.clone() {
            match self.ast.nodes[n].kind {
                NodeKind::AliasDecl(a) => roots.push(self.ast.aliases[a].ty),
                NodeKind::StructDecl(s) => {
                    roots.extend(self.ast.structs[s].fields.iter().filter_map(|f| f.ty))
                }
                NodeKind::EnumDecl(e) => roots.extend(
                    self.ast.enums[e]
                        .variants
                        .iter()
                        .flat_map(|v| v.fields.iter().filter_map(|f| f.ty)),
                ),
                NodeKind::FnDecl(f) if !self.ast.functions[f].is_nested => {
                    roots.extend(self.ast.functions[f].params.iter().filter_map(|p| p.ty));
                    roots.extend(self.ast.functions[f].rets.iter().copied());
                }
                NodeKind::VarDecl { ty, .. } => roots.extend(ty),
                _ => {}
            }
        }
        for t in roots {
            self.constant_dimensions(t, true);
        }
    }

    pub fn freeze_constant_sizes(&mut self, t: TypeId) {
        self.constant_dimensions(t, false);
    }

    fn constant_dimensions(&mut self, t: TypeId, global: bool) {
        if !global && self.ast.types[t].alias_use {
            return;
        }
        let mut children = Vec::new();
        match self.ast.types[t].kind.clone() {
            TypeKind::Array { sub, size_expr, .. } => {
                if let Some(expr) = size_expr {
                    if global {
                        self.const_expr_names(expr, "array size", &mut |tc, n, _| {
                            tc.ast.nodes[n].const_global_scope = true;
                        });
                    } else {
                        // Local dimensions are checked now, before their type
                        // becomes a generic argument or nested signature.
                        let size = self.array_size(t);
                        self.ast.nodes[expr].const_size = Some(size);
                    }
                }
                children.push(sub);
            }
            TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => children.push(sub),
            TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => children = args,
            TypeKind::Variant { adt, .. } => children.push(adt),
            TypeKind::Fn { args, rets, .. } => {
                children = args;
                children.extend(rets);
            }
            _ => {}
        }
        for child in children {
            self.constant_dimensions(child, global);
        }
    }
}
