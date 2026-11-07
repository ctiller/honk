//! Where a `with` declares the copies it made (effects §3.2): beside the
//! function each copies, so the copy sees what that function's body names.

use crate::ast::*;
use crate::clone::{children, clone_fn};

/// Places each copy `d` of function `f` the with made, or appends it to
/// the with's statements.
pub fn place_copies(
    ast: &mut Ast,
    body: NodeId,
    stmts: &mut Vec<NodeId>,
    beside: Vec<(FnId, NodeId)>,
) {
    for (f, d) in beside {
        // A copy of a copy this pass made goes beside each declaration
        // of the copy inside this with, nested functions included (a
        // clone of a function holding a with keeps the copies made for
        // it): there it sees what the copy's body names, and the
        // handlers of this with around it. Declared outside this with,
        // what the copy names is visible here too.
        if ast.functions[f].name.contains("__with") {
            let name = ast.functions[f].name.clone();
            let mut blocks = Vec::new();
            for &s in stmts.iter().chain(std::iter::once(&body)) {
                blocks_declaring(ast, s, &name, &mut blocks);
            }
            if !blocks.is_empty() {
                for (k, (b, i)) in blocks.into_iter().enumerate() {
                    let dk = match (k, ast.nodes[d].kind.clone()) {
                        (0, _) => d,
                        (_, NodeKind::FnDecl(g)) => {
                            let l = ast.functions[g].line;
                            clone_fn(ast, g, l).0
                        }
                        _ => d,
                    };
                    if let NodeKind::Block { stmts, .. } = &mut ast.nodes[b].kind {
                        stmts.insert(i + 1, dk);
                    }
                }
                continue;
            }
        }
        if !place_beside(ast, body, f, d) {
            stmts.push(d);
        }
    }
}

/// Declares `d` right after nested function `f`'s declaration, in its
/// block within `region`; false if `f` is not declared there.
fn place_beside(ast: &mut Ast, region: NodeId, f: FnId, d: NodeId) -> bool {
    let mut blocks = Vec::new();
    fn collect(ast: &Ast, n: NodeId, out: &mut Vec<NodeId>) {
        if matches!(
            ast.nodes[n].kind,
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
        ) {
            return;
        }
        if matches!(ast.nodes[n].kind, NodeKind::Block { .. }) {
            out.push(n);
        }
        children(ast, n, |c| collect(ast, c, out));
    }
    collect(ast, region, &mut blocks);
    for b in blocks {
        let NodeKind::Block { stmts, .. } = &ast.nodes[b].kind else {
            continue;
        };
        let Some(i) = stmts
            .iter()
            .position(|&s| matches!(ast.nodes[s].kind, NodeKind::FnDecl(g) if g == f))
        else {
            continue;
        };
        if let NodeKind::Block { stmts, .. } = &mut ast.nodes[b].kind {
            stmts.insert(i + 1, d);
        }
        return true;
    }
    false
}

/// Each block under `n`, nested functions' bodies included, that declares a
/// function named `name`, with the declaration's index in it (in reverse
/// order within a block, so inserting after each keeps the others valid).
fn blocks_declaring(ast: &Ast, n: NodeId, name: &str, out: &mut Vec<(NodeId, usize)>) {
    if let NodeKind::FnDecl(g) = ast.nodes[n].kind {
        if let Some(b) = ast.functions[g].body {
            blocks_declaring(ast, b, name, out);
        }
        return;
    }
    if let NodeKind::Block { stmts, .. } = &ast.nodes[n].kind {
        for (i, &s) in stmts.iter().enumerate().rev() {
            if matches!(ast.nodes[s].kind, NodeKind::FnDecl(g) if ast.functions[g].name == name) {
                out.push((n, i));
            }
        }
    }
    children(ast, n, |c| blocks_declaring(ast, c, name, out));
}
