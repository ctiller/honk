//! A block literal that may `return` from the function it is written in
//! (language §7.6), copied into its receiver (effects §3.4): its `return v`
//! records `v` in that function's variables and leaves the copy; after the
//! copy's call, the function returns what was recorded.

use crate::ast::*;
use crate::clone::children;

fn ident(ast: &mut Ast, name: &str, line: crate::diag::Line) -> NodeId {
    ast.new_node(
        NodeKind::Ident {
            name: name.to_string(),
            ns: String::new(),
        },
        line,
    )
}

fn default_of(ast: &mut Ast, t: TypeId, line: crate::diag::Line) -> NodeId {
    let callee = ident(ast, "default", line);
    ast.new_node(
        NodeKind::Call {
            callee,
            tyargs: vec![t],
            args: Vec::new(),
            trailing: None,
        },
        line,
    )
}

fn var_decl(
    ast: &mut Ast,
    name: &str,
    ty: Option<TypeId>,
    init: NodeId,
    line: crate::diag::Line,
) -> NodeId {
    ast.new_node(
        NodeKind::VarDecl {
            is_var: true,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![name.to_string()],
            ns: String::new(),
            ty,
            inits: vec![init],
            doc: String::new(),
        },
        line,
    )
}

fn assign(ast: &mut Ast, name: &str, rhs: NodeId, line: crate::diag::Line) -> NodeId {
    let lhs = ident(ast, name, line);
    ast.new_node(
        NodeKind::Assign {
            op: crate::token::TType::Assign,
            lhs,
            rhs,
        },
        line,
    )
}

/// The returns `recv` needs, by name: the flag and value variables and
/// what the copy returns when leaving early.
pub struct Escape {
    pub flag: String,
    pub value: String,
    pub copy_ret: Option<TypeId>,
}

/// Rewrites each `return v` in `n` (not in nested functions or blocks) to
/// record `v` and leave the receiver's copy.
pub fn rewrite_returns(ast: &mut Ast, n: NodeId, e: &Escape) {
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        rewrite_returns(ast, c, e);
    }
    let NodeKind::Return { vals, .. } = ast.nodes[n].kind.clone() else {
        return;
    };
    let line = ast.nodes[n].line;
    let mut stmts = Vec::new();
    if let Some(&v) = vals.first() {
        stmts.push(assign(ast, &e.value, v, line));
    }
    let t = ast.new_node(NodeKind::BoolLit(true), line);
    stmts.push(assign(ast, &e.flag, t, line));
    let leave_vals = e
        .copy_ret
        .map(|r| vec![default_of(ast, r, line)])
        .unwrap_or_default();
    let leave = ast.new_node(
        NodeKind::Return {
            vals: leave_vals,
            from: String::new(),
            ns: String::new(),
        },
        line,
    );
    stmts.push(leave);
    ast.nodes[n].kind = NodeKind::Block {
        stmts,
        tail: None,
        broken_at: -1,
    };
}

/// The declarations to put before the call, and the check after it: `var
/// flag = false; var value: T = default<T>();`, `if flag { return value; }`.
pub fn around_call(
    ast: &mut Ast,
    e: &Escape,
    ret: TypeId,
    line: crate::diag::Line,
) -> (Vec<NodeId>, NodeId) {
    let f = ast.new_node(NodeKind::BoolLit(false), line);
    let flag = var_decl(ast, &e.flag, None, f, line);
    let d = default_of(ast, ret, line);
    let value = var_decl(ast, &e.value, Some(ret), d, line);
    let cond = ident(ast, &e.flag, line);
    let v = ident(ast, &e.value, line);
    let ret_stmt = ast.new_node(
        NodeKind::Return {
            vals: vec![v],
            from: String::new(),
            ns: String::new(),
        },
        line,
    );
    let then_b = ast.new_node(
        NodeKind::Block {
            stmts: vec![ret_stmt],
            tail: None,
            broken_at: -1,
        },
        line,
    );
    let check = ast.new_node(
        NodeKind::IfExpr {
            cond,
            then_b,
            else_b: None,
        },
        line,
    );
    (vec![flag, value], check)
}

/// The function whose body holds `l`, innermost first.
pub fn enclosing_fn(ast: &Ast, l: crate::diag::Line) -> Option<FnId> {
    let inside = |f: &SFunction| {
        f.line.file_idx == l.file_idx
            && (f.line.line, f.line.col) <= (l.line, l.col)
            && (l.line, l.col) <= (f.end.line, f.end.col)
    };
    (0..ast.functions.len())
        .filter(|&f| ast.functions[f].body.is_some() && inside(&ast.functions[f]))
        .min_by_key(|&f| {
            let x = &ast.functions[f];
            (x.end.line - x.line.line, x.end.col)
        })
}
