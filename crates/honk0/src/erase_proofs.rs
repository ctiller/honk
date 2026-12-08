use std::collections::HashSet;

use crate::ast::*;
use crate::clone::children;
use crate::diag::Diagnostic;

mod demand_sigs;
mod scope;
mod sorries;

pub use scope::{DISCHARGE, is_discharge_call};
pub use sorries::collect_sorries;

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
                && !ast.functions[t].is_nested
                && ast.functions[t].ns == ns
                && ast.functions[t].name == name
                && ast.functions[t].is_proof == is_proof
                && ast.functions[t].is_spec == is_spec
                && ((ast.functions[f].params.is_empty()
                    && ast.functions[f].generics.is_empty()
                    && !ast.functions[f].has_rets)
                    || demand_sigs::same_params(ast, f, t))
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

    // A `spec fn` demand's implementation (proofs §4.4).
    for d in 0..fn_len {
        if !ast.functions[d].is_demand || !ast.functions[d].is_spec || ast.functions[d].is_proof {
            continue;
        }
        for t in 0..fn_len {
            if t != d
                && !ast.functions[t].is_demand
                && !ast.functions[t].is_by_only
                && ast.functions[t].is_spec
                && !ast.functions[t].is_proof
                && !ast.functions[t].is_nested
                && ast.functions[t].ns == ast.functions[d].ns
                && ast.functions[t].name == ast.functions[d].name
                && demand_sigs::same_params(ast, d, t)
            {
                demand_sigs::check_impl(ast, d, t);
            }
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
            // (a block's function is the block's, not the namespace's,
            // language §11.1; other parameter types declare an overload)
            if t != d
                && !ast.functions[t].is_demand
                && !ast.functions[t].is_by_only
                && !ast.functions[t].is_spec
                && !ast.functions[t].is_proof
                && !ast.functions[t].is_nested
                && ast.functions[t].ns == ns
                && ast.functions[t].name == name
                && demand_sigs::same_params(ast, d, t)
            {
                demand_sigs::check_impl(ast, d, t);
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
        // A block's functions, which an unqualified call names before the
        // namespace's (language §11.1), with the stack length they hold at.
        let mut locals = demand_sigs::outer_locals(ast, f);
        let mut to_visit = vec![(body, locals.len())];
        let mut errs = Vec::new();
        while let Some((curr, depth)) = to_visit.pop() {
            locals.truncate(depth);
            if let NodeKind::Block { stmts, .. } = &ast.nodes[curr].kind {
                for &st in stmts {
                    if let NodeKind::FnDecl(g) = ast.nodes[st].kind {
                        locals.push(ast.functions[g].name.clone());
                    }
                }
            }
            match &ast.nodes[curr].kind {
                NodeKind::Call { callee, .. } => {
                    if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind
                        && !(ns.is_empty() && locals.contains(name))
                    {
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
            let n = locals.len();
            children(ast, curr, |c| to_visit.push((c, n)));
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

fn check_tracked_linear_obligations(ast: &mut Ast) {
    if !ast.structs.iter().any(|s| s.is_tracked) {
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
            }
        }
    }
}

/// honk0 always runs as `--admit` (tools §7.6): every proof is assumed,
/// so none is checked here.
pub fn erase_proofs(ast: &mut Ast) {
    crate::lower_effects::bind_source_names(ast);
    collect_sorries(ast);
    scope::check_function_evidence(ast);
    scope::add_discharge_methods(ast);
    connect_demands_and_by_blocks(ast);
    check_tracked_linear_obligations(ast);
    crate::spec_types::check_ghost_types(ast);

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
    for (i, s) in ast.structs.iter_mut().enumerate() {
        s.fields.retain(|f| !f.is_spec);
        if !s.invariants.is_empty() {
            ast.surface.invariant_structs.insert(i);
        }
        s.invariants.clear();
    }
    for e in &mut ast.enums {
        e.invariants.clear();
    }

    // `runtime_check()` discharges stay as run-time checks (stages §6.1).
    crate::runtime_checks::lower(ast, &spec_field_names);
    crate::default_thunks::add(ast);

    // 1. Unwrap TypeKind::Refined in ast.types and aliases
    for tid in 0..ast.types.len() {
        if matches!(ast.types[tid].kind, TypeKind::Refined { .. }) {
            ast.surface.refined_types.insert(tid);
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
            let mut reads = Vec::new();
            let mut by = nid;
            while let NodeKind::ProofBy { expr, by_block } = ast.nodes[inner].kind {
                reads.extend(ghost_reads(ast, by_block));
                by = by_block;
                inner = expr;
            }
            if !reads.is_empty() {
                ast.surface.ghost_reads.insert(nid, reads);
            }
            let inner_kind = ast.nodes[inner].kind.clone();
            let inner_end = ast.nodes[inner].end;
            ast.nodes[nid].kind = inner_kind;
            // (diagnostics name the expression, not its `by`)
            ast.nodes[nid].line = ast.nodes[inner].line;
            ast.nodes[nid].end = inner_end;
            if ast.surface.fliterals.contains(&inner) {
                ast.surface.fliterals.insert(nid);
            }
            if let Some(&ev) = ast.surface.evidence_of.get(&inner) {
                by = ev;
            }
            ast.surface.evidence_of.insert(nid, by);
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
        // An erased statement's reads are checked where it stood.
        let mut kept = Vec::new();
        let mut erased: Vec<NodeId> = Vec::new();
        for &s in &stmts {
            if is_ghost_stmt(ast, s) {
                erased.push(s);
            } else {
                kept.push(s);
            }
        }
        if let Some(t) = tail
            && is_ghost_stmt(ast, t)
        {
            tail = None;
            erased.push(t);
        }
        for s in erased {
            let reads = ghost_reads(ast, s);
            if reads.is_empty() {
                continue;
            }
            let line = ast.nodes[s].line;
            let ph = ast.new_node(
                NodeKind::Block {
                    stmts: Vec::new(),
                    tail: None,
                    broken_at: -1,
                },
                line,
            );
            ast.surface.ghost_reads.insert(ph, reads);
            let at = stmts.iter().position(|&x| x == s);
            match at {
                // (in its place among the statements kept)
                Some(i) => {
                    let before = stmts[..i].iter().filter(|&&x| kept.contains(&x)).count();
                    kept.insert(before, ph);
                }
                None => kept.push(ph),
            }
        }
        stmts = kept;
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
    // Spec code's integers and reals, exact where it runs (proofs §4.6).
    crate::spec_exact::lower(ast);
    for sf in &mut ast.functions {
        sf.contracts.clear();
        sf.by_block = None;
        if is_erased_fn(sf) {
            sf.broken = true;
            sf.broken_sig = true;
        }
    }
    for e in 0..ast.effects.len() {
        for i in 0..ast.effects[e].members.len() {
            let m = &ast.effects[e].members[i];
            let ns = &ast.effects[e].ns;
            let never = m.contracts.iter().any(|c| {
                c.kind == ContractKind::Ensures
                    && const_eval(ast, ns, &m.params, c.expr, 0) == Some(Cv::Bool(false))
            });
            let m = &mut ast.effects[e].members[i];
            m.never_resumes = never;
            m.contracts.clear();
        }
    }
}

/// A compile-time constant (language §3.1).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cv {
    Int(i64),
    Bool(bool),
}

/// The constant a member's contract expression `n` evaluates to, reading
/// the globals of namespace `ns`, where its capability is declared
/// (§11.1); None where it is not constant (it names `result`, a parameter,
/// or anything else).
fn const_eval(ast: &Ast, ns: &str, params: &[Param], n: NodeId, depth: usize) -> Option<Cv> {
    use crate::token::TType;
    if depth > 32 {
        return None;
    }
    match &ast.nodes[n].kind {
        NodeKind::BoolLit(b) => Some(Cv::Bool(*b)),
        NodeKind::IntLit { val, .. } => Some(Cv::Int(*val)),
        NodeKind::Unary { op, expr } => {
            match (op, const_eval(ast, ns, params, *expr, depth + 1)?) {
                (TType::Not, Cv::Bool(b)) => Some(Cv::Bool(!b)),
                (TType::Minus, Cv::Int(v)) => v.checked_neg().map(Cv::Int),
                _ => None,
            }
        }
        NodeKind::Binary { op, lhs, rhs } => {
            let l = const_eval(ast, ns, params, *lhs, depth + 1)?;
            let r = const_eval(ast, ns, params, *rhs, depth + 1)?;
            match (l, r) {
                (Cv::Bool(a), Cv::Bool(b)) => match op {
                    TType::AndAnd => Some(Cv::Bool(a && b)),
                    TType::OrOr => Some(Cv::Bool(a || b)),
                    TType::Eq => Some(Cv::Bool(a == b)),
                    TType::Neq => Some(Cv::Bool(a != b)),
                    _ => None,
                },
                (Cv::Int(a), Cv::Int(b)) => match op {
                    TType::Eq => Some(Cv::Bool(a == b)),
                    TType::Neq => Some(Cv::Bool(a != b)),
                    TType::Lt => Some(Cv::Bool(a < b)),
                    TType::Gt => Some(Cv::Bool(a > b)),
                    TType::LtEq => Some(Cv::Bool(a <= b)),
                    TType::GtEq => Some(Cv::Bool(a >= b)),
                    TType::Plus => a.checked_add(b).map(Cv::Int),
                    TType::Minus => a.checked_sub(b).map(Cv::Int),
                    _ => None,
                },
                _ => None,
            }
        }
        NodeKind::Ident { name, ns: ins } => {
            if !ins.is_empty() || name == "result" || params.iter().any(|p| &p.name == name) {
                return None;
            }
            for &g in &ast.globals {
                if let NodeKind::VarDecl {
                    is_var: false,
                    names,
                    ns: gns,
                    inits,
                    ..
                } = &ast.nodes[g].kind
                    && gns == ns
                    && names.len() == 1
                    && &names[0] == name
                    && inits.len() == 1
                {
                    return const_eval(ast, ns, &[], inits[0], depth + 1);
                }
            }
            None
        }
        _ => None,
    }
}

/// The identifiers proof code `n` reads that it does not declare itself
/// (a quantifier's binders, its own locals), outside nested functions.
fn ghost_reads(ast: &Ast, n: NodeId) -> Vec<NodeId> {
    let mut bound: HashSet<String> = HashSet::new();
    let mut idents = Vec::new();
    let mut stack = vec![n];
    while let Some(c) = stack.pop() {
        match &ast.nodes[c].kind {
            NodeKind::Ident { ns, .. } if ns.is_empty() => idents.push(c),
            NodeKind::VarDecl { names, .. } => bound.extend(names.iter().cloned()),
            NodeKind::ForLoop { var, idx_var, .. } => {
                bound.insert(var.clone());
                bound.insert(idx_var.clone());
            }
            NodeKind::FunVal { params, .. } => {
                bound.extend(params.iter().map(|p| p.name.clone()));
            }
            NodeKind::FnDecl(_) => continue,
            _ => {}
        }
        children(ast, c, |k| stack.push(k));
    }
    idents.retain(
        |&i| matches!(&ast.nodes[i].kind, NodeKind::Ident { name, .. } if !bound.contains(name)),
    );
    idents.sort_unstable();
    idents
}
