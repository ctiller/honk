//! A block literal that may `return` from the function it is written in
//! (language §7.6), copied into its receiver (effects §3.4): its `return v`
//! records `v` in that function's variables and leaves the copy; after the
//! copy's call, the function returns what was recorded.

use crate::ast::*;
use crate::clone::children;

pub fn ident(ast: &mut Ast, name: &str, line: crate::diag::Line) -> NodeId {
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

/// `let name = init;`
pub fn let_decl(ast: &mut Ast, name: &str, init: NodeId, line: crate::diag::Line) -> NodeId {
    let d = var_decl(ast, name, None, init, line);
    if let NodeKind::VarDecl { is_var, .. } = &mut ast.nodes[d].kind {
        *is_var = false;
    }
    d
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

/// The returns `recv` needs, by name: the flag variable, a variable per
/// result of the function returned from, and what the copy returns when
/// leaving early.
pub struct Escape {
    pub flag: String,
    pub values: Vec<String>,
    pub copy_ret: Vec<TypeId>,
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
    if vals.len() == e.values.len() {
        for (name, &v) in e.values.iter().zip(&vals) {
            stmts.push(assign(ast, name, v, line));
        }
    } else if let [v] = vals[..] {
        // `return g()` of a call with the function's several results.
        let names: Vec<String> = e.values.iter().map(|x| format!("{x}_r")).collect();
        let decl = ast.new_node(
            NodeKind::VarDecl {
                is_var: false,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: names.clone(),
                ns: String::new(),
                ty: None,
                inits: vec![v],
                doc: String::new(),
            },
            line,
        );
        stmts.push(decl);
        for (name, r) in e.values.iter().zip(&names) {
            let rv = ident(ast, r, line);
            stmts.push(assign(ast, name, rv, line));
        }
    }
    let t = ast.new_node(NodeKind::BoolLit(true), line);
    stmts.push(assign(ast, &e.flag, t, line));
    let leave_vals = e
        .copy_ret
        .iter()
        .map(|&r| default_of(ast, r, line))
        .collect();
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
/// flag = false; var value_k: T_k = default<T_k>();` for each result,
/// `if flag { return value_0, …; }`.
pub fn around_call(
    ast: &mut Ast,
    e: &Escape,
    rets: &[TypeId],
    line: crate::diag::Line,
) -> (Vec<NodeId>, NodeId) {
    let f = ast.new_node(NodeKind::BoolLit(false), line);
    let mut decls = vec![var_decl(ast, &e.flag, None, f, line)];
    let mut vals = Vec::new();
    for (name, &ret) in e.values.iter().zip(rets) {
        let d = default_of(ast, ret, line);
        decls.push(var_decl(ast, name, Some(ret), d, line));
        vals.push(ident(ast, name, line));
    }
    let cond = ident(ast, &e.flag, line);
    let ret_stmt = ast.new_node(
        NodeKind::Return {
            vals,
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
    (decls, check)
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
