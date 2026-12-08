//! Local refinement obligations retain their lexical evidence after proof erasure.
use super::*;

fn scopes(ast: &Ast, id: NodeId, by: Option<NodeId>, out: &mut HashMap<NodeId, NodeId>) {
    if let Some(by) = by {
        out.insert(id, by);
    }
    match ast.nodes[id].kind {
        NodeKind::FnDecl(_) => return,
        NodeKind::FunVal { body, .. } => {
            scopes(ast, body, None, out);
            return;
        }
        NodeKind::WithExpr {
            ref handler_args,
            ref inline_members,
            body,
            ..
        } => {
            for &arg in handler_args {
                scopes(ast, arg, by, out);
            }
            for member in inline_members {
                scopes(ast, member.body, None, out);
            }
            scopes(ast, body, by, out);
            return;
        }
        NodeKind::ProofBy { expr, by_block } => {
            // (statement evidence covers no conversion: proofs §4.8)
            let inner = if ast.surface.stmt_evid.contains(&by_block) {
                by
            } else {
                Some(by_block)
            };
            scopes(ast, expr, inner, out);
            scopes(ast, by_block, None, out);
            return;
        }
        NodeKind::AssertStmt { expr, by_block } => {
            scopes(ast, expr, by, out);
            if let Some(proof) = by_block {
                scopes(ast, proof, None, out);
            }
            return;
        }
        NodeKind::ContractStmt(ref c) => {
            let expr = match ast.nodes[c.expr].kind {
                NodeKind::ProofBy { expr, by_block } => {
                    scopes(ast, by_block, None, out);
                    expr
                }
                _ => c.expr,
            };
            scopes(ast, expr, by, out);
            return;
        }
        NodeKind::CalcStmt(ref steps) => {
            for step in steps {
                if let Some(lhs) = step.lhs {
                    scopes(ast, lhs, by, out);
                }
                scopes(ast, step.rhs, by, out);
                if let Some(proof) = step.by_block {
                    scopes(ast, proof, None, out);
                }
            }
            return;
        }
        _ => {}
    }
    children(ast, id, |child| scopes(ast, child, by, out));
}

fn value_site(ast: &Ast, mut id: NodeId) -> NodeId {
    loop {
        id = match ast.nodes[id].kind {
            NodeKind::ProofBy { expr, .. } => expr,
            NodeKind::Block { tail: Some(t), .. } => t,
            _ => return id,
        };
    }
}

pub(super) fn predicates(
    ast: &Ast,
    ty: TypeId,
    ns: &str,
    seen: &mut HashSet<TypeId>,
) -> Vec<NodeId> {
    if !seen.insert(ty)
        || matches!(&ast.types[ty].kind, TypeKind::Generic { args, .. } if args.is_empty())
    {
        return vec![];
    }
    match &ast.types[ty].kind {
        TypeKind::Refined { base, pred } => {
            let mut found = predicates(ast, *base, ns, seen);
            found.push(*pred);
            found
        }
        TypeKind::Unresolved { name, ns: q, .. } | TypeKind::Generic { name, ns: q, .. } => {
            let ns = if q.is_empty() { ns } else { q };
            crate::resolve::lookup_alias(ast, name, ns, false)
                .map(|a| predicates(ast, ast.aliases[a].ty, &ast.aliases[a].ns, seen))
                .unwrap_or_default()
        }
        _ => vec![],
    }
}

pub(super) fn generic_alias(ast: &Ast, ty: TypeId, ns: &str, seen: &mut HashSet<TypeId>) -> bool {
    if !seen.insert(ty)
        || matches!(&ast.types[ty].kind, TypeKind::Generic { args, .. } if args.is_empty())
    {
        return false;
    }
    match &ast.types[ty].kind {
        TypeKind::Refined { base, .. } => generic_alias(ast, *base, ns, seen),
        TypeKind::Unresolved { name, ns: q, .. } | TypeKind::Generic { name, ns: q, .. } => {
            let ns = if q.is_empty() { ns } else { q };
            crate::resolve::lookup_alias(ast, name, ns, false).is_some_and(|a| {
                let alias = &ast.aliases[a];
                !alias.generics.is_empty() || generic_alias(ast, alias.ty, &alias.ns, seen)
            })
        }
        _ => false,
    }
}

/// Bind the implicit subject lexically so predicate-local names keep their scope.
/// Borrow the subject: testing a refinement must not copy or move its value.
pub(super) fn predicate_value(ast: &mut Ast, pred: NodeId, name: &str) -> NodeId {
    let line = ast.nodes[pred].line;
    let subject = ident(ast, name, line);
    let alias = binding(ast, "it", subject, line);
    if let NodeKind::VarDecl { by_ref, .. } = &mut ast.nodes[alias].kind {
        *by_ref = true;
    }
    let value = clone_tree(ast, pred);
    block(ast, vec![alias], Some(value), line)
}

fn checked_value(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    value: NodeId,
    ty: TypeId,
    ns: &str,
    evidence: &mut HashMap<NodeId, NodeId>,
) -> NodeId {
    let site = value_site(ast, value);
    let by = evidence.get(&site).copied();
    let Some(at) = runtime_check_in(ast, by) else {
        return value;
    };
    let predicates = predicates(ast, ty, ns, &mut HashSet::new());
    if predicates.is_empty() {
        return value;
    }
    if generic_alias(ast, ty, ns, &mut HashSet::new()) {
        checks.errors.push((
            at,
            "runtime generic refined aliases require a concrete refinement type".to_owned(),
        ));
        return value;
    }
    let line = ast.nodes[site].line;
    let name = format!("#honk_contract_refinement_{}", ast.nodes.len());
    let bound = binding(ast, &name, value, line);
    // Perform the destination conversion before testing its refinement.
    // Proof erasure removes the refinement from this temporary's type.
    if let NodeKind::VarDecl { ty: target, .. } = &mut ast.nodes[bound].kind {
        *target = Some(ty);
    }
    let mut stmts = vec![bound];
    for pred in predicates {
        if checks.evaluable(ast, pred, ns, at) {
            let cond = predicate_value(ast, pred, &name);
            stmts.push(check(ast, cond, "refinement contract failed", line));
        } else if checks.typed {
            let (_, message) = checks.errors.pop().expect("eligibility diagnostic");
            stmts.push(deferred_error(ast, at, message));
        }
    }
    let result = ident(ast, &name, line);
    // A later destination obligation still belongs to this source value,
    // even after an inner cast/binding has become a checked value block.
    if let Some(by) = by {
        evidence.insert(result, by);
    }
    block(ast, stmts, Some(result), line)
}

fn walk(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    id: NodeId,
    function: Option<&SFunction>,
    ns: &str,
    local: bool,
    evidence: &mut HashMap<NodeId, NodeId>,
) {
    if matches!(ast.nodes[id].kind, NodeKind::FnDecl(_)) {
        return;
    }
    if let NodeKind::WithExpr {
        handler_args,
        inline_members,
        body,
        ..
    } = ast.nodes[id].kind.clone()
    {
        for arg in handler_args {
            walk(checks, ast, arg, function, ns, local, evidence);
        }
        for member in inline_members {
            walk(checks, ast, member.body, function, ns, false, evidence);
        }
        walk(checks, ast, body, function, ns, local, evidence);
        return;
    }
    let mut kids = vec![];
    children(ast, id, |child| kids.push(child));
    for child in kids {
        let local = local && !matches!(ast.nodes[id].kind, NodeKind::FunVal { .. });
        let typed = checks.typed;
        // Proof blocks are erased, so their explicit eligibility errors cannot
        // wait for ordinary typechecking. The proved payload keeps its context.
        let proof = match &ast.nodes[id].kind {
            NodeKind::ProofBy { by_block, .. } => *by_block == child,
            NodeKind::AssertStmt { .. } | NodeKind::ContractStmt(_) | NodeKind::CalcStmt(_) => true,
            _ => false,
        };
        checks.typed &= !proof;
        walk(checks, ast, child, function, ns, local, evidence);
        checks.typed = typed;
    }
    match ast.nodes[id].kind.clone() {
        NodeKind::AsCast { ty, .. } => {
            let original = ast.new_node(ast.nodes[id].kind.clone(), ast.nodes[id].line);
            if let Some(&by) = evidence.get(&id) {
                evidence.insert(original, by);
            }
            let value = checked_value(checks, ast, original, ty, ns, evidence);
            if value != original {
                ast.nodes[id].kind = ast.nodes[value].kind.clone();
            }
        }
        NodeKind::VarDecl {
            ty: Some(ty),
            inits,
            names,
            by_ref,
            ..
        } => {
            let checked = inits.iter().any(|&v| {
                runtime_check_in(ast, evidence.get(&value_site(ast, v)).copied()).is_some()
            });
            if checked
                && (by_ref || names.len() != inits.len())
                && !predicates(ast, ty, ns, &mut HashSet::new()).is_empty()
            {
                checks.errors.push((
                    id,
                    "refined reference or multiple-result binding requires explicit value bindings"
                        .to_owned(),
                ));
                return;
            }
            if !by_ref && names.len() == inits.len() {
                let values = inits
                    .into_iter()
                    .map(|v| checked_value(checks, ast, v, ty, ns, evidence))
                    .collect();
                if let NodeKind::VarDecl { inits, .. } = &mut ast.nodes[id].kind {
                    *inits = values;
                }
            }
        }
        NodeKind::Return { vals, from, ns } => {
            let Some(function) = function else { return };
            let belongs = if from.is_empty() {
                local
            } else {
                from == function.name && (ns.is_empty() || ns == function.ns)
            };
            if !belongs || vals.len() != function.rets.len() {
                return;
            }
            // Keep a named return as a move; a value temporary would copy it.
            if vals.len() == 1
                && let NodeKind::Ident { ns, .. } = ast.nodes[vals[0]].kind.clone()
                && ns.is_empty()
                && let Some(at) = runtime_check_in(ast, evidence.get(&vals[0]).copied())
            {
                let ty = function.rets[0];
                let predicates = predicates(ast, ty, &function.ns, &mut HashSet::new());
                if !predicates.is_empty()
                    && !generic_alias(ast, ty, &function.ns, &mut HashSet::new())
                {
                    let line = ast.nodes[vals[0]].line;
                    let name = format!("#honk_contract_refinement_{}", ast.nodes.len());
                    let bound = binding(ast, &name, vals[0], line);
                    let mut stmts = vec![bound];
                    for pred in predicates {
                        if checks.evaluable(ast, pred, &function.ns, at) {
                            let cond = predicate_value(ast, pred, &name);
                            stmts.push(check(ast, cond, "refinement contract failed", line));
                        } else if checks.typed {
                            let (_, message) = checks.errors.pop().expect("eligibility diagnostic");
                            stmts.push(deferred_error(ast, at, message));
                        }
                    }
                    let ret = ast.new_node(ast.nodes[id].kind.clone(), ast.nodes[id].line);
                    stmts.push(ret);
                    ast.nodes[id].kind = NodeKind::Block {
                        stmts,
                        tail: None,
                        broken_at: -1,
                    };
                    return;
                }
            }
            let vals = vals
                .iter()
                .zip(&function.rets)
                .map(|(&v, &t)| checked_value(checks, ast, v, t, &function.ns, evidence))
                .collect();
            if let NodeKind::Return { vals: target, .. } = &mut ast.nodes[id].kind {
                *target = vals;
            }
        }
        _ => {}
    }
}

pub(super) fn lower(checks: &mut Checks<'_>, ast: &mut Ast) {
    let nfns = ast.functions.len();
    for fid in 0..nfns {
        let f = ast.functions[fid].clone();
        checks.typed = false;
        for c in &f.contracts {
            let root = if c.kind == ContractKind::Decreases {
                match ast.nodes[c.expr].kind {
                    NodeKind::ProofBy { expr, by_block } => {
                        lower_scope(checks, ast, by_block, None, &f.ns);
                        expr
                    }
                    _ => c.expr,
                }
            } else {
                c.expr
            };
            lower_scope(checks, ast, root, None, &f.ns);
        }
        if let Some(by) = f.by_block {
            lower_scope(checks, ast, by, None, &f.ns);
        }
        let Some(body) = f.body else { continue };
        let mut evidence = HashMap::new();
        scopes(ast, body, None, &mut evidence);
        checks.typed = !(f.is_spec || f.is_proof || f.is_property || f.is_demand || f.is_by_only);
        walk(checks, ast, body, Some(&f), &f.ns, true, &mut evidence);
        if f.rets.len() == 1 {
            let site = value_site(ast, body);
            if runtime_check_in(ast, evidence.get(&site).copied()).is_some()
                && !predicates(ast, f.rets[0], &f.ns, &mut HashSet::new()).is_empty()
                && !matches!(
                    ast.nodes[site].kind,
                    NodeKind::Block { .. } | NodeKind::Return { .. }
                )
            {
                // Replace the value in place; its original expression runs exactly once.
                let original = ast.new_node(ast.nodes[site].kind.clone(), ast.nodes[site].line);
                if let Some(&by) = evidence.get(&site) {
                    evidence.insert(original, by);
                }
                let result = checked_value(checks, ast, original, f.rets[0], &f.ns, &mut evidence);
                if result != original {
                    ast.nodes[site].kind = ast.nodes[result].kind.clone();
                }
            }
        }
    }
    checks.typed = true;
    for handler in ast.handlers.clone() {
        for member in handler.members {
            lower_scope(checks, ast, member.body, None, &handler.ns);
        }
    }
    for root in ast.globals.clone() {
        let ns = match &ast.nodes[root].kind {
            NodeKind::VarDecl { ns, .. } => ns.clone(),
            _ => String::new(),
        };
        lower_scope(checks, ast, root, None, &ns);
    }
    checks.typed = false;
}

fn lower_scope(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    root: NodeId,
    function: Option<&SFunction>,
    ns: &str,
) {
    let mut evidence = HashMap::new();
    scopes(ast, root, None, &mut evidence);
    walk(checks, ast, root, function, ns, false, &mut evidence);
}
