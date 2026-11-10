use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::clone::children;
use crate::diag::Diagnostic;

fn is_expr_ident_name(ast: &Ast, nid: NodeId, vname: &str) -> bool {
    let mut cur = nid;
    loop {
        match &ast.nodes[cur].kind {
            NodeKind::Ident { name, .. } => return name == vname,
            // `&t` only borrows `t`: a move names the value itself.
            NodeKind::ProofBy { expr, .. } => cur = *expr,
            _ => return false,
        }
    }
}

/// Whether every function `name` may call takes a reference at parameter
/// `pos`: an argument there is lent, not moved, written with `&` or not
/// (language §4.1: a reference parameter binds its argument by reference,
/// and the `&` is redundant there).
fn lends_at(ast: &Ast, name: &str, ns: &str, pos: usize) -> bool {
    let (leaf, q_ns, _) = split_name(name, ns);
    let fns = ast
        .find_ns(q_ns)
        .and_then(|t| t.function_map.get(leaf))
        .or_else(|| ast.find_ns("").and_then(|t| t.function_map.get(leaf)));
    let mut any = false;
    for &f in fns.into_iter().flatten() {
        let Some(p) = ast.functions[f].params.get(pos) else {
            continue;
        };
        any = true;
        if !p
            .ty
            .is_some_and(|t| matches!(ast.types[t].kind, TypeKind::Ref { .. }))
        {
            return false;
        }
    }
    any
}

/// Where `vname` is next named after a statement of `stmts` that surely
/// moves it (one that is not a branch or a loop, so the move always
/// happens): that use reads a value that is gone.
fn used_after_move(
    ast: &Ast,
    stmts: &[NodeId],
    tail: Option<NodeId>,
    vname: &str,
) -> Option<crate::diag::Line> {
    let straight = |n: NodeId| {
        !matches!(
            ast.nodes[n].kind,
            NodeKind::IfExpr { .. }
                | NodeKind::While { .. }
                | NodeKind::ForLoop { .. }
                | NodeKind::LoopExpr { .. }
                | NodeKind::MatchExpr { .. }
                | NodeKind::Block { .. }
                | NodeKind::WithExpr { .. }
                | NodeKind::FnDecl(_)
        )
    };
    let moved = stmts
        .iter()
        .position(|&s| straight(s) && is_var_consumed_in(ast, &[s], None, vname))?;
    for &s in stmts[moved + 1..].iter().chain(tail.iter()) {
        // A new declaration of the name ends the moved value's scope.
        if let NodeKind::VarDecl { names, .. } = &ast.nodes[s].kind
            && names.iter().any(|n| n == vname)
        {
            return None;
        }
        if let Some(at) = first_mention(ast, s, vname) {
            return Some(at);
        }
    }
    None
}

fn first_mention(ast: &Ast, n: NodeId, vname: &str) -> Option<crate::diag::Line> {
    if let NodeKind::Ident { name, ns } = &ast.nodes[n].kind
        && name == vname
        && ns.is_empty()
    {
        return Some(ast.nodes[n].line);
    }
    let mut found = None;
    children(ast, n, |c| {
        if found.is_none() {
            found = first_mention(ast, c, vname);
        }
    });
    found
}

fn is_var_consumed_in(ast: &Ast, stmts: &[NodeId], tail: Option<NodeId>, vname: &str) -> bool {
    let mut to_visit = Vec::new();
    for &s in stmts {
        to_visit.push(s);
    }
    if let Some(t) = tail {
        // A block's trailing value is moved out of it (proofs §4.1).
        if is_expr_ident_name(ast, t, vname) {
            return true;
        }
        to_visit.push(t);
    }
    while let Some(curr) = to_visit.pop() {
        match &ast.nodes[curr].kind {
            NodeKind::Call { args, callee, .. } => {
                // `h.run()` consumes `h` as its receiver.
                let (fname, fns, first) = match &ast.nodes[*callee].kind {
                    NodeKind::Dot { obj, name, .. } => {
                        if is_expr_ident_name(ast, *obj, vname) && !lends_at(ast, name, "", 0) {
                            return true;
                        }
                        (name.as_str(), "", 1)
                    }
                    NodeKind::Ident { name, ns } => (name.as_str(), ns.as_str(), 0),
                    _ => ("", "", 0),
                };
                for (i, &arg) in args.iter().enumerate() {
                    if is_expr_ident_name(ast, arg, vname) && !lends_at(ast, fname, fns, first + i)
                    {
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

fn connect_demands_and_by_blocks(ast: &mut Ast) {
    let fn_len = ast.functions.len();
    for f in 0..fn_len {
        if !ast.functions[f].is_by_only {
            continue;
        }
        let ns = ast.functions[f].ns.clone();
        let name = ast.functions[f].name.clone();
        let is_proof = ast.functions[f].is_proof;
        let is_spec = ast.functions[f].is_spec;
        let bb = ast.functions[f].by_block;
        let props = ast.functions[f].verified_props.clone();
        let cf = ast.functions[f].checkfree;
        let mut found = false;
        for t in 0..fn_len {
            if t != f
                && !ast.functions[t].is_by_only
                && ast.functions[t].ns == ns
                && ast.functions[t].name == name
                && ast.functions[t].is_proof == is_proof
                && ast.functions[t].is_spec == is_spec
            {
                found = true;
                if ast.functions[t].by_block.is_none() {
                    ast.functions[t].by_block = bb;
                }
                ast.functions[t].checkfree |= cf;
                for p in &props {
                    if !ast.functions[t].verified_props.contains(p) {
                        ast.functions[t].verified_props.push(p.clone());
                    }
                }
            }
        }
        if !found {
            let line = ast.functions[f].name_at;
            let end = ast.functions[f].end;
            let kind = if is_proof { "proof" } else { "function" };
            let qname = ast.functions[f].qname.clone();
            ast.report(Diagnostic {
                file_idx: line.file_idx,
                line: line.line,
                col: line.col,
                end_line: end.line,
                end_col: end.col,
                message: format!("out-of-line 'by' block for undeclared {kind} '{qname}'"),
                ..Default::default()
            });
        }
    }

    let mut unimplemented_fn_demands: Vec<usize> = Vec::new();
    for d in 0..fn_len {
        if !ast.functions[d].is_demand
            || ast.functions[d].is_spec
            || ast.functions[d].is_proof
            || ast.functions[d].is_extern
        {
            continue;
        }
        let ns = ast.functions[d].ns.clone();
        let name = ast.functions[d].name.clone();
        let cf = ast.functions[d].checkfree;
        let props = ast.functions[d].verified_props.clone();
        let bb = ast.functions[d].by_block;
        let mut implemented = false;
        for t in 0..fn_len {
            if t != d
                && !ast.functions[t].is_demand
                && !ast.functions[t].is_by_only
                && !ast.functions[t].is_spec
                && !ast.functions[t].is_proof
                && ast.functions[t].ns == ns
                && ast.functions[t].name == name
            {
                implemented = true;
                ast.functions[t].checkfree |= cf;
                for p in &props {
                    if !ast.functions[t].verified_props.contains(p) {
                        ast.functions[t].verified_props.push(p.clone());
                    }
                }
                if ast.functions[t].by_block.is_none() {
                    ast.functions[t].by_block = bb;
                }
            }
        }
        if !implemented {
            unimplemented_fn_demands.push(d);
        }
    }

    // Check calls to unimplemented executable demands and constructions of open structs
    for f in 0..fn_len {
        if ast.functions[f].is_spec
            || ast.functions[f].is_proof
            || ast.functions[f].is_demand
            || ast.functions[f].is_by_only
        {
            continue;
        }
        let Some(body) = ast.functions[f].body else {
            continue;
        };
        let fn_ns = ast.functions[f].ns.clone();
        let mut to_visit = vec![body];
        let mut errs = Vec::new();
        while let Some(curr) = to_visit.pop() {
            match &ast.nodes[curr].kind {
                NodeKind::Call { callee, .. } => {
                    if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                        let (leaf, qns, _) =
                            split_name(name, if ns.is_empty() { &fn_ns } else { ns });
                        for &d in &unimplemented_fn_demands {
                            if ast.functions[d].name == leaf
                                && (ast.functions[d].ns == qns || ast.functions[d].ns.is_empty())
                            {
                                errs.push((
                                    curr,
                                    format!(
                                        "function {} is an unimplemented demand",
                                        ast.functions[d].qname
                                    ),
                                ));
                                break;
                            }
                        }
                    }
                }
                NodeKind::StructLit { ty, .. } => {
                    if let TypeKind::Struct { st, .. } = ast.types[*ty].kind
                        && ast.structs[st].is_open
                    {
                        errs.push((
                            curr,
                            format!(
                                "struct {} is an open demand struct with no concrete definition",
                                ast.structs[st].qname
                            ),
                        ));
                    }
                }
                _ => {}
            }
            children(ast, curr, |c| to_visit.push(c));
        }
        for (nid, msg) in errs {
            let line = ast.nodes[nid].line;
            let end = ast.nodes[nid].end;
            ast.report(Diagnostic {
                file_idx: line.file_idx,
                line: line.line,
                col: line.col,
                end_line: end.line,
                end_col: end.col,
                message: msg,
                ..Default::default()
            });
        }
    }
}

/// The tracked struct a literal of type `ty` builds, if any.
fn tracked_struct_name(ast: &Ast, ty: TypeId) -> Option<String> {
    match &ast.types[ty].kind {
        TypeKind::Struct { st, .. } if ast.structs[*st].is_tracked => {
            Some(ast.structs[*st].name.clone())
        }
        TypeKind::Unresolved { name, .. } | TypeKind::Generic { name, .. } => ast
            .structs
            .iter()
            .find(|s| s.name == *name && s.is_tracked)
            .map(|s| s.name.clone()),
        _ => None,
    }
}

/// Struct literals typed by a `const for <S> in types<...>` binder, with the
/// types it takes: the fragment unrolls once per entry (language §6.5), so
/// `S { ... }` builds each of them.
fn binder_literal_types(ast: &Ast) -> HashMap<NodeId, Vec<TypeId>> {
    let mut out = HashMap::new();
    for nid in 0..ast.nodes.len() {
        let NodeKind::ConstFor {
            names,
            source: ExpansionSource::Types,
            types,
            ..
        } = &ast.nodes[nid].kind
        else {
            continue;
        };
        let Some(binder) = names.first() else {
            continue;
        };
        let mut stack = Vec::new();
        children(ast, nid, |c| stack.push(c));
        while let Some(c) = stack.pop() {
            match &ast.nodes[c].kind {
                NodeKind::ConstFor { names, .. } if names.contains(binder) => continue,
                NodeKind::StructLit { ty, .. } => {
                    if let TypeKind::Generic { name, .. } | TypeKind::Unresolved { name, .. } =
                        &ast.types[*ty].kind
                        && name == binder
                    {
                        out.insert(c, types.clone());
                    }
                }
                _ => {}
            }
            children(ast, c, |g| stack.push(g));
        }
    }
    out
}

fn check_tracked_linear_obligations(ast: &mut Ast) {
    if !ast.structs.iter().any(|s| s.is_tracked) {
        return;
    }
    let binder_types = binder_literal_types(ast);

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
                // A program's handle, as `p.build(...)` returns it (§11.3).
                if let NodeKind::Call { callee, .. } = &ast.nodes[unwrapped_init].kind
                    && let NodeKind::Dot { obj, name, .. } = &ast.nodes[*callee].kind
                    && name == "build"
                    && let NodeKind::Ident { name: prog, ns } = &ast.nodes[*obj].kind
                    && ast
                        .surface
                        .programs
                        .keys()
                        .any(|&f| ast.functions[f].qname == Ast::qualified_name(ns, prog))
                    && !is_var_consumed_in(ast, &stmts[i + 1..], tail, vname)
                {
                    let line = ast
                        .surface
                        .decl_names_at
                        .get(&stmt_id)
                        .and_then(|v| v.get(names.iter().position(|n| n == vname)?))
                        .copied()
                        .unwrap_or(ast.nodes[stmt_id].line);
                    let msg = format!(
                        "tracked value {vname} of type Program<{}> is dropped without being consumed",
                        Ast::qualified_name(ns, prog)
                    );
                    ast.report(Diagnostic::new(line.file_idx, line.line, line.col, msg));
                    continue;
                }
                if let NodeKind::StructLit { ty, .. } = ast.nodes[unwrapped_init].kind {
                    let struct_opt = match binder_types.get(&unwrapped_init) {
                        Some(ts) => ts.iter().find_map(|&t| tracked_struct_name(ast, t)),
                        None => tracked_struct_name(ast, ty),
                    };
                    if let Some(sname) = struct_opt {
                        let remaining_stmts = &stmts[i + 1..];
                        if let Some(at) = used_after_move(ast, remaining_stmts, tail, vname) {
                            let msg = format!(
                                "tracked value {vname} is used after it was moved (proofs §4.1: a tracked value is move-only)"
                            );
                            ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
                            continue;
                        }
                        if !is_var_consumed_in(ast, remaining_stmts, tail, vname) {
                            let line = ast
                                .surface
                                .decl_names_at
                                .get(&stmt_id)
                                .and_then(|v| v.get(names.iter().position(|n| n == vname)?))
                                .copied()
                                .unwrap_or(ast.nodes[stmt_id].line);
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

/// honk0 always runs as `--admit` (tools §7.6): every proof is assumed,
/// so none is checked here.
pub fn erase_proofs(ast: &mut Ast) {
    connect_demands_and_by_blocks(ast);
    check_tracked_linear_obligations(ast);

    let spec_field_names: HashSet<String> = ast
        .structs
        .iter()
        .flat_map(|s| {
            s.fields
                .iter()
                .filter(|f| f.is_spec)
                .map(|f| f.name.clone())
        })
        .collect();
    for s in &mut ast.structs {
        s.fields.retain(|f| !f.is_spec);
        s.invariants.clear();
    }
    for e in &mut ast.enums {
        e.invariants.clear();
    }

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

    // 2. Unwrap NodeKind::ProofBy and strip spec field initializers in ast.nodes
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
        if !spec_field_names.is_empty()
            && let NodeKind::StructLit { ref mut inits, .. } = ast.nodes[nid].kind
        {
            inits.retain(|fi| !spec_field_names.contains(&fi.name));
        }
    }

    // 3. Remove ghost statements and spec field assignments from blocks
    for nid in 0..ast.nodes.len() {
        let (mut stmts, mut tail) = match &ast.nodes[nid].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => continue,
        };
        let is_ghost_stmt = |ast: &Ast, stmt_id: NodeId| -> bool {
            match &ast.nodes[stmt_id].kind {
                NodeKind::AssertStmt { .. }
                | NodeKind::ContractStmt(_)
                | NodeKind::CalcStmt(_)
                | NodeKind::RevealStmt { .. } => true,
                NodeKind::FnDecl(fid) => {
                    let sf = &ast.functions[*fid];
                    sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only
                }
                NodeKind::Assign { lhs, .. } if !spec_field_names.is_empty() => {
                    matches!(&ast.nodes[*lhs].kind, NodeKind::Dot { name, .. } if spec_field_names.contains(name))
                }
                _ => false,
            }
        };
        stmts.retain(|&stmt_id| !is_ghost_stmt(ast, stmt_id));
        if let Some(t) = tail
            && is_ghost_stmt(ast, t)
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

    // 4. Remove is_spec, is_proof, is_property, is_demand, and is_by_only functions
    let is_erased_fn = |sf: &SFunction| {
        sf.is_spec || sf.is_proof || sf.is_property || sf.is_demand || sf.is_by_only
    };
    ast.topdecls.retain(|&nid| {
        if let NodeKind::FnDecl(fid) = ast.nodes[nid].kind {
            !is_erased_fn(&ast.functions[fid])
        } else {
            true
        }
    });

    for ns in ast.namespaces.values_mut() {
        for fns in ns.function_map.values_mut() {
            fns.retain(|&fid| !is_erased_fn(&ast.functions[fid]));
        }
        ns.function_map.retain(|_, fns| !fns.is_empty());
    }

    crate::runtime_contracts::lower(ast, &spec_field_names);
    for sf in &mut ast.functions {
        sf.contracts.clear();
        sf.by_block = None;
        if is_erased_fn(sf) {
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
