//! Borrows that follow a tracked value's local move (language §9.8): after
//! the move, the program rebinds each borrow's slot to the destination.
use crate::ast::*;
use crate::diag::Line;
use crate::token::TType;
use std::collections::HashMap;

/// Inserts `slot .= &target;` after each statement in `follows`, for each
/// of its borrows' slots and new targets.
pub(super) fn apply(ast: &mut Ast, follows: &HashMap<NodeId, Vec<(FieldPath, FieldPath)>>) {
    if follows.is_empty() {
        return;
    }
    for b in 0..ast.nodes.len() {
        let NodeKind::Block { stmts, .. } = &ast.nodes[b].kind else {
            continue;
        };
        if !stmts.iter().any(|s| follows.contains_key(s)) {
            continue;
        }
        let mut out = Vec::new();
        for s in stmts.clone() {
            out.push(s);
            for (slot, target) in follows.get(&s).into_iter().flatten() {
                out.push(rebind(ast, s, slot, target));
            }
        }
        if let NodeKind::Block { stmts, .. } = &mut ast.nodes[b].kind {
            *stmts = out;
        }
    }
}

/// `slot .= &target;` at statement `at`.
fn rebind(ast: &mut Ast, at: NodeId, slot: &FieldPath, target: &FieldPath) -> NodeId {
    let line = ast.nodes[at].line;
    let lhs = place(ast, slot, line);
    let inner = place(ast, target, line);
    let rhs = ast.new_node(
        NodeKind::Unary {
            op: TType::BitAnd,
            expr: inner,
        },
        line,
    );
    ast.nodes[rhs].synth = true;
    ast.nodes[rhs].expr_type = ast.nodes[lhs].expr_type;
    let a = ast.new_node(
        NodeKind::Assign {
            op: TType::DotAssign,
            lhs,
            rhs,
        },
        line,
    );
    ast.nodes[a].expr_type = Some(ast.void_type);
    a
}

/// The expression naming `p`: a local and its struct fields.
fn place(ast: &mut Ast, p: &FieldPath, line: Line) -> NodeId {
    let (name, ty) = (ast.vardefs[p.0].name.clone(), ast.vardefs[p.0].ty);
    let mut n = ast.new_node(
        NodeKind::Ident {
            name,
            ns: String::new(),
        },
        line,
    );
    ast.nodes[n].vdef = Some(p.0);
    ast.nodes[n].expr_type = ty;
    let mut t = ty.expect("a followed place is typed");
    for &f in &p.1 {
        let TypeKind::Struct { inst: Some(i), .. } = ast.types[t].kind else {
            unreachable!("a followed place is a struct field path");
        };
        let st = ast.structinsts[i].st;
        let name = ast.structs[st].fields[f].name.clone();
        t = ast.structinsts[i].ftypes[f].expect("a followed field is typed");
        let d = ast.new_node(
            NodeKind::Dot {
                obj: n,
                name,
                ns: String::new(),
                incomplete: false,
            },
            line,
        );
        ast.nodes[d].field_idx = f as i32;
        ast.nodes[d].expr_type = Some(t);
        n = d;
    }
    n
}
