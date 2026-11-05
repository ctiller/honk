use std::collections::HashSet;

use crate::ast::*;
use crate::clone::children;
use crate::diag::Diagnostic;

fn dump_assertion_expr(ast: &Ast, nid: NodeId) -> String {
    let mut s = String::new();
    if let NodeKind::Binary { op, lhs, rhs } = &ast.nodes[nid].kind {
        crate::dump::dump_operand(ast, &mut s, *lhs, 0, false, false);
        s.push(' ');
        s.push_str(op.name());
        s.push(' ');
        crate::dump::dump_operand(ast, &mut s, *rhs, 0, false, false);
    } else {
        crate::dump::dump_node(ast, nid, &mut s, 0, false);
    }
    s
}

fn has_step_or_sorry(ast: &Ast, bb_id: NodeId) -> bool {
    let mut to_visit = vec![bb_id];
    while let Some(curr) = to_visit.pop() {
        match &ast.nodes[curr].kind {
            NodeKind::Call { callee, .. } => {
                if let NodeKind::Ident { ref name, .. } = ast.nodes[*callee].kind
                    && name == "sorry"
                {
                    return true;
                }
            }
            NodeKind::AssertStmt { .. } | NodeKind::CalcStmt(_) => {
                return true;
            }
            _ => {}
        }
        children(ast, curr, |c| to_visit.push(c));
    }
    false
}

fn is_unproved_assertion(ast: &Ast, by_block: Option<NodeId>) -> bool {
    let Some(bb_id) = by_block else {
        return true;
    };
    match &ast.nodes[bb_id].kind {
        NodeKind::Block { stmts, tail, .. } => {
            if stmts.is_empty() && tail.is_none() {
                return true;
            }
            !has_step_or_sorry(ast, bb_id)
        }
        _ => false,
    }
}

fn is_expr_ident_name(ast: &Ast, nid: NodeId, vname: &str) -> bool {
    let mut cur = nid;
    loop {
        match &ast.nodes[cur].kind {
            NodeKind::Ident { name, .. } => return name == vname,
            NodeKind::Unary { expr, .. } | NodeKind::AsCast { expr, .. } => cur = *expr,
            NodeKind::ProofBy { expr, .. } => cur = *expr,
            _ => return false,
        }
    }
}

fn is_var_consumed_in(ast: &Ast, stmts: &[NodeId], tail: Option<NodeId>, vname: &str) -> bool {
    let mut to_visit = Vec::new();
    for &s in stmts {
        to_visit.push(s);
    }
    if let Some(t) = tail {
        to_visit.push(t);
    }
    while let Some(curr) = to_visit.pop() {
        match &ast.nodes[curr].kind {
            NodeKind::Call { args, .. } => {
                for &arg in args {
                    if is_expr_ident_name(ast, arg, vname) {
                        return true;
                    }
                }
            }
            NodeKind::Return { vals, .. } => {
                for &val in vals {
                    if is_expr_ident_name(ast, val, vname) {
                        return true;
                    }
                }
            }
            _ => {}
        }
        children(ast, curr, |child| to_visit.push(child));
    }
    false
}

fn check_unproved_assertions(ast: &mut Ast) {
    for f in 0..ast.functions.len() {
        let is_verified = ast.functions[f].checkfree || !ast.functions[f].verified_props.is_empty();
        if !is_verified {
            continue;
        }
        let Some(body) = ast.functions[f].body else {
            continue;
        };
        let mut unproved = Vec::new();
        let mut to_visit = vec![body];
        while let Some(nid) = to_visit.pop() {
            if let NodeKind::AssertStmt { expr, by_block } = ast.nodes[nid].kind
                && is_unproved_assertion(ast, by_block)
            {
                unproved.push((nid, expr));
            }
            children(ast, nid, |c| to_visit.push(c));
        }
        for (nid, expr) in unproved {
            let dumped = dump_assertion_expr(ast, expr);
            let line = ast.nodes[nid].line;
            let end = ast.nodes[nid].end;
            ast.report(Diagnostic {
                file_idx: line.file_idx,
                line: line.line,
                col: line.col,
                end_line: end.line,
                end_col: end.col,
                message: format!("failed to prove assertion: {}", dumped),
                ..Default::default()
            });
        }
    }
}

fn check_tracked_linear_obligations(ast: &mut Ast) {
    let tracked_struct_indices: HashSet<usize> = ast
        .structs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_tracked)
        .map(|(i, _)| i)
        .collect();

    if tracked_struct_indices.is_empty() {
        return;
    }

    for nid in 0..ast.nodes.len() {
        let (stmts, tail) = match &ast.nodes[nid].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => continue,
        };
        for (i, &stmt_id) in stmts.iter().enumerate() {
            let (names, inits) = match &ast.nodes[stmt_id].kind {
                NodeKind::VarDecl { names, inits, .. } => (names.clone(), inits.clone()),
                _ => continue,
            };
            for (vname, &init_id) in names.iter().zip(inits.iter()) {
                let mut unwrapped_init = init_id;
                while let NodeKind::ProofBy { expr, .. } = ast.nodes[unwrapped_init].kind {
                    unwrapped_init = expr;
                }
                if let NodeKind::StructLit { ty, .. } = ast.nodes[unwrapped_init].kind {
                    let struct_opt = match &ast.types[ty].kind {
                        TypeKind::Struct { st, .. } if tracked_struct_indices.contains(st) => {
                            Some(ast.structs[*st].name.clone())
                        }
                        TypeKind::Unresolved { name, .. } | TypeKind::Generic { name, .. } => {
                            if let Some(st) = ast
                                .structs
                                .iter()
                                .position(|s| s.name == *name && s.is_tracked)
                            {
                                Some(ast.structs[st].name.clone())
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if let Some(sname) = struct_opt {
                        let remaining_stmts = &stmts[i + 1..];
                        if !is_var_consumed_in(ast, remaining_stmts, tail, vname) {
                            let line = ast.nodes[stmt_id].line;
                            let end = ast.nodes[stmt_id].end;
                            ast.report(Diagnostic {
                                        file_idx: line.file_idx,
                                        line: line.line,
                                        col: line.col,
                                        end_line: end.line,
                                        end_col: end.col,
                                        message: format!(
                                            "tracked value {} of type {} is dropped without discharging its obligation",
                                            vname, sname
                                        ),
                                        ..Default::default()
                                    });
                        }
                    }
                }
            }
        }
    }
}

pub fn erase_proofs(ast: &mut Ast, admit: bool) {
    if !admit {
        check_unproved_assertions(ast);
    }
    check_tracked_linear_obligations(ast);

    // 1. Unwrap TypeKind::Refined in ast.types and aliases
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
    for alias in &mut ast.aliases {
        let mut cur = alias.ty;
        while let TypeKind::Refined { base, .. } = ast.types[cur].kind {
            cur = base;
        }
        alias.ty = cur;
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

    // 3. Remove ghost statements from blocks
    for nid in 0..ast.nodes.len() {
        let (mut stmts, mut tail) = match &ast.nodes[nid].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => continue,
        };
        stmts.retain(|&stmt_id| {
            !matches!(
                ast.nodes[stmt_id].kind,
                NodeKind::AssertStmt { .. }
                    | NodeKind::ContractStmt(_)
                    | NodeKind::CalcStmt(_)
                    | NodeKind::RevealStmt { .. }
            )
        });
        if let Some(t) = tail
            && matches!(
                ast.nodes[t].kind,
                NodeKind::AssertStmt { .. }
                    | NodeKind::ContractStmt(_)
                    | NodeKind::CalcStmt(_)
                    | NodeKind::RevealStmt { .. }
            )
        {
            tail = None;
        }
        if let NodeKind::Block {
            stmts: ref mut b_stmts,
            tail: ref mut b_tail,
            ..
        } = ast.nodes[nid].kind
        {
            *b_stmts = stmts;
            *b_tail = tail;
        }
    }

    // 4. Remove is_spec, is_proof, and is_property functions from topdecls and namespaces
    ast.topdecls.retain(|&nid| {
        if let NodeKind::FnDecl(fid) = ast.nodes[nid].kind {
            !ast.functions[fid].is_spec
                && !ast.functions[fid].is_proof
                && !ast.functions[fid].is_property
        } else {
            true
        }
    });

    for ns in ast.namespaces.values_mut() {
        for fns in ns.function_map.values_mut() {
            fns.retain(|&fid| {
                !ast.functions[fid].is_spec
                    && !ast.functions[fid].is_proof
                    && !ast.functions[fid].is_property
            });
        }
        ns.function_map.retain(|_, fns| !fns.is_empty());
    }

    // Clear contracts from functions and effect members
    for sf in &mut ast.functions {
        sf.contracts.clear();
        if sf.is_spec || sf.is_proof || sf.is_property {
            sf.broken = true;
            sf.broken_sig = true;
        }
    }
    for eff in &mut ast.effects {
        for m in &mut eff.members {
            m.contracts.clear();
        }
    }
}
