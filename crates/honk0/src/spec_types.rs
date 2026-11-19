//! Spec code's ghost-only types `int`, `nat` and `real` (proofs §4.6). In
//! type position each is a type: the resolver leaves it a generic-like name,
//! which spec code keeps until it is erased. One in executable code is a
//! compile error.

use std::collections::HashSet;

use crate::ast::*;
use crate::clone::children;
use crate::diag::Diagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecTy {
    Int,
    Nat,
    Real,
}

impl SpecTy {
    pub fn of_name(name: &str) -> Option<Self> {
        match name {
            "int" => Some(Self::Int),
            "nat" => Some(Self::Nat),
            "real" => Some(Self::Real),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Nat => "nat",
            Self::Real => "real",
        }
    }
}

/// The spec type `tid` names, if it is one.
pub fn spec_type(ast: &Ast, tid: TypeId) -> Option<SpecTy> {
    match &ast.types[tid].kind {
        TypeKind::Generic { name, ns, args, .. } | TypeKind::Unresolved { name, ns, args, .. }
            if ns.is_empty() && args.is_empty() =>
        {
            SpecTy::of_name(name)
        }
        _ => None,
    }
}

struct Ghosts {
    seen: HashSet<TypeId>,
    found: Vec<(TypeId, SpecTy)>,
}

impl Ghosts {
    /// Every spec type `tid` holds, a refinement's predicate aside (it is
    /// spec code).
    fn ty(&mut self, ast: &Ast, tid: TypeId, depth: usize) {
        if depth > 100 || !self.seen.insert(tid) {
            return;
        }
        if let Some(s) = spec_type(ast, tid) {
            self.found.push((tid, s));
            return;
        }
        match &ast.types[tid].kind {
            TypeKind::Array { sub, .. }
            | TypeKind::Slice { sub }
            | TypeKind::Ref { sub, .. }
            | TypeKind::Refined { base: sub, .. } => self.ty(ast, *sub, depth + 1),
            TypeKind::Struct { args, .. }
            | TypeKind::Enum { args, .. }
            | TypeKind::Unresolved { args, .. }
            | TypeKind::Generic { args, .. } => {
                for &a in args {
                    self.ty(ast, a, depth + 1);
                }
            }
            TypeKind::Fn { args, rets, .. } => {
                for &a in args.iter().chain(rets) {
                    self.ty(ast, a, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// The types executable code at `id` names, skipping spec code: claims,
    /// contracts, `calc` steps, `by` blocks and the values of `spec` fields.
    fn node(&mut self, ast: &Ast, id: NodeId, spec_fields: &HashSet<String>) {
        match &ast.nodes[id].kind {
            NodeKind::FnDecl(_)
            | NodeKind::AssertStmt { .. }
            | NodeKind::ContractStmt(_)
            | NodeKind::CalcStmt(_)
            | NodeKind::RevealStmt { .. } => return,
            NodeKind::ProofBy { expr, .. } => {
                self.node(ast, *expr, spec_fields);
                return;
            }
            NodeKind::StructLit { ty, inits, .. } => {
                self.ty(ast, *ty, 0);
                for fi in inits {
                    if !spec_fields.contains(&fi.name) {
                        self.node(ast, fi.val, spec_fields);
                    }
                }
                return;
            }
            NodeKind::VarDecl { ty: Some(t), .. } | NodeKind::AsCast { ty: t, .. } => {
                self.ty(ast, *t, 0);
            }
            NodeKind::Call { tyargs, .. } => {
                for &t in tyargs {
                    self.ty(ast, t, 0);
                }
            }
            NodeKind::ForLoop {
                var_type, idx_type, ..
            } => {
                for t in var_type.iter().chain(idx_type) {
                    self.ty(ast, *t, 0);
                }
            }
            NodeKind::FunVal { params, .. } => {
                for p in params {
                    if let Some(t) = p.ty {
                        self.ty(ast, t, 0);
                    }
                }
            }
            _ => {}
        }
        children(ast, id, |c| self.node(ast, c, spec_fields));
    }
}

/// Reports each spec type executable code names (proofs §4.6): an
/// executable function's signature or local, a field other than `spec`, a
/// cast, a type argument.
pub fn check_ghost_types(ast: &mut Ast) {
    let spec_fields: HashSet<String> = (ast.structs.iter())
        .flat_map(|s| {
            s.fields
                .iter()
                .filter(|f| f.is_spec)
                .map(|f| f.name.clone())
        })
        .collect();
    let mut g = Ghosts {
        seen: HashSet::new(),
        found: Vec::new(),
    };
    for st in &ast.structs {
        for f in st.fields.iter().filter(|f| !f.is_spec) {
            if let Some(t) = f.ty {
                g.ty(ast, t, 0);
            }
        }
    }
    for en in &ast.enums {
        for v in &en.variants {
            for t in v.fields.iter().filter_map(|f| f.ty) {
                g.ty(ast, t, 0);
            }
        }
    }
    for sf in &ast.functions {
        if sf.is_spec || sf.is_proof || sf.is_property || sf.is_by_only {
            continue;
        }
        for t in sf
            .params
            .iter()
            .filter_map(|p| p.ty)
            .chain(sf.rets.iter().copied())
        {
            g.ty(ast, t, 0);
        }
        if let Some(b) = sf.body {
            g.node(ast, b, &spec_fields);
        }
    }
    for &d in &ast.topdecls {
        if matches!(ast.nodes[d].kind, NodeKind::VarDecl { .. }) {
            g.node(ast, d, &spec_fields);
        }
    }
    let mut found = g.found;
    found.sort_by_key(|&(t, _)| {
        let l = ast.types[t].line;
        (l.file_idx, l.line, l.col)
    });
    found.dedup_by_key(|&mut (t, _)| {
        let l = ast.types[t].line;
        (l.file_idx, l.line, l.col)
    });
    for (t, s) in found {
        let l = ast.types[t].line;
        let name = s.name();
        ast.report(Diagnostic {
            file_idx: l.file_idx,
            line: l.line,
            col: l.col,
            end_line: l.line,
            end_col: l.col + name.len(),
            message: format!(
                "{name} is a ghost-only type: executable code cannot use it (proofs §4.6)"
            ),
            ..Default::default()
        });
    }
}
