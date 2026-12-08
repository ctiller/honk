//! Assign expression evidence to contained obligations before lowering them.
use crate::ast::*;
use crate::clone::children;

pub(super) fn inherit(ast: &mut Ast) {
    let mut bodies: Vec<_> = ast.functions.iter().filter_map(|f| f.body).collect();
    // Standalone named members are function boundaries, not function children.
    bodies.extend(
        ast.handlers
            .iter()
            .flat_map(|h| h.members.iter().map(|m| m.body)),
    );
    for f in ast.functions.clone() {
        if let Some(by) = f.by_block {
            walk(ast, by, None);
        }
        for c in f.contracts {
            // The contract's own evidence proves its claim, not its computation.
            let root = match ast.nodes[c.expr].kind {
                NodeKind::ProofBy { expr, by_block } => {
                    walk(ast, by_block, None);
                    expr
                }
                _ => c.expr,
            };
            walk(ast, root, None);
        }
    }
    bodies.extend(ast.globals.iter().copied());
    for body in bodies {
        walk(ast, body, None);
    }
}

fn walk(ast: &mut Ast, id: NodeId, enclosing: Option<NodeId>) {
    let mut by = enclosing;
    match ast.nodes[id].kind.clone() {
        NodeKind::FnDecl(_) => return,
        NodeKind::FunVal { body, .. } => {
            walk(ast, body, None);
            return;
        }
        NodeKind::WithExpr {
            handler_args,
            inline_members,
            body,
            ..
        } => {
            for arg in handler_args {
                walk(ast, arg, enclosing);
            }
            for member in inline_members {
                walk(ast, member.body, None);
            }
            walk(ast, body, enclosing);
            return;
        }
        NodeKind::ProofBy { expr, by_block } => {
            // Statement evidence covers only the statement's own claim or
            // operation, not computing its expressions (proofs §4.8).
            let inner = if ast.surface.stmt_evid.contains(&by_block) {
                enclosing
            } else {
                Some(by_block)
            };
            walk(ast, expr, inner);
            walk(ast, by_block, None);
            return;
        }
        NodeKind::AssertStmt { expr, by_block } => {
            by = by_block.or(by);
            ast.nodes[id].kind = NodeKind::AssertStmt { expr, by_block: by };
            walk(ast, expr, enclosing);
            if let Some(proof) = by_block {
                walk(ast, proof, None);
            }
            return;
        }
        NodeKind::CalcStmt(mut steps) => {
            // Step-local evidence, including an empty block, masks the
            // surrounding expression evidence for this proof obligation.
            for step in &mut steps {
                step.by_block = step.by_block.or(by);
            }
            ast.nodes[id].kind = NodeKind::CalcStmt(steps.clone());
            for step in steps {
                if let Some(lhs) = step.lhs {
                    walk(ast, lhs, enclosing);
                }
                walk(ast, step.rhs, enclosing);
                if let Some(proof) = step.by_block {
                    walk(ast, proof, None);
                }
            }
            return;
        }
        NodeKind::ContractStmt(mut contract) => {
            if let NodeKind::ProofBy { expr, by_block } = ast.nodes[contract.expr].kind {
                walk(ast, expr, enclosing);
                walk(ast, by_block, None);
                return;
            }
            if let Some(by_block) = by {
                let expr = contract.expr;
                contract.expr =
                    ast.new_node(NodeKind::ProofBy { expr, by_block }, ast.nodes[expr].line);
                ast.nodes[id].kind = NodeKind::ContractStmt(contract.clone());
            }
            let expr = match ast.nodes[contract.expr].kind {
                NodeKind::ProofBy { expr, .. } => expr,
                _ => contract.expr,
            };
            walk(ast, expr, enclosing);
            return;
        }
        _ => {}
    }
    let mut kids = Vec::new();
    children(ast, id, |child| kids.push(child));
    for child in kids {
        walk(ast, child, by);
    }
}
