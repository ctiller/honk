use crate::ast::{Ast, NodeKind, TypeKind};

pub fn erase_proofs(ast: &mut Ast) {
    // 1. Unwrap TypeKind::Refined in ast.types
    for tid in 0..ast.types.len() {
        if matches!(ast.types[tid].kind, TypeKind::Refined { .. }) {
            let mut cur = tid;
            let mut cq = ast.types[tid].cq;
            let mut tracked = ast.types[tid].tracked;
            let mut ix = ast.types[tid].ix.clone();
            while let TypeKind::Refined { base, .. } = ast.types[cur].kind {
                cur = base;
                cq = cq || ast.types[cur].cq;
                tracked = tracked || ast.types[cur].tracked;
                if ix.is_none() {
                    ix = ast.types[cur].ix.clone();
                }
            }
            let target_kind = ast.types[cur].kind.clone();
            ast.types[tid].kind = target_kind;
            ast.types[tid].cq = cq;
            ast.types[tid].tracked = tracked;
            if ast.types[tid].ix.is_none() {
                ast.types[tid].ix = ix;
            }
        }
    }

    // 2. Unwrap NodeKind::ProofBy in ast.nodes
    for nid in 0..ast.nodes.len() {
        if matches!(ast.nodes[nid].kind, NodeKind::ProofBy { .. }) {
            let mut inner = nid;
            while let NodeKind::ProofBy { expr, .. } = ast.nodes[inner].kind {
                inner = expr;
            }
            let inner_kind = ast.nodes[inner].kind.clone();
            let inner_end = ast.nodes[inner].end;
            ast.nodes[nid].kind = inner_kind;
            ast.nodes[nid].end = inner_end;
        }
    }

    // 3. Remove ghost statements from blocks (and replace in ast.nodes)
    for nid in 0..ast.nodes.len() {
        if let NodeKind::Block { ref stmts, .. } = ast.nodes[nid].kind {
            let filtered: Vec<_> = stmts
                .iter()
                .copied()
                .filter(|&stmt_id| {
                    !matches!(
                        ast.nodes[stmt_id].kind,
                        NodeKind::AssertStmt { .. }
                            | NodeKind::ContractStmt(_)
                            | NodeKind::CalcStmt(_)
                            | NodeKind::RevealStmt { .. }
                    )
                })
                .collect();
            if let NodeKind::Block { ref mut stmts, .. } = ast.nodes[nid].kind {
                *stmts = filtered;
            }
        }
    }

    // 4. Remove is_spec and is_proof functions from topdecls and NamespaceTable::function_map
    ast.topdecls.retain(|&nid| {
        if let NodeKind::FnDecl(fid) = ast.nodes[nid].kind {
            !ast.functions[fid].is_spec && !ast.functions[fid].is_proof
        } else {
            true
        }
    });

    for ns in ast.namespaces.values_mut() {
        for fns in ns.function_map.values_mut() {
            fns.retain(|&fid| !ast.functions[fid].is_spec && !ast.functions[fid].is_proof);
        }
        ns.function_map.retain(|_, fns| !fns.is_empty());
    }

    // Clear contracts from functions and effect members
    for sf in &mut ast.functions {
        sf.contracts.clear();
    }
    for eff in &mut ast.effects {
        for m in &mut eff.members {
            m.contracts.clear();
        }
    }
}
