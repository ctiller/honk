//! `continue` and `break` that leave a region to a loop around it (language
//! §6.4). A region that unwinds becomes a function (effects §3.2), which a
//! loop exit cannot leave, so such a loop's body becomes one too, whose
//! result says how the iteration ended:
//!
//! ```text
//! while c { B }
//! ```
//!
//! becomes
//!
//! ```text
//! while c { fn __region_lbN() -> i64 { B'; 0 }
//!           let k = __region_lbN();
//!           if k == 1 { continue; }  if k == 2 { break; } }
//! ```
//!
//! where `B'` is `B` with its own `continue` as `return 1 from
//! __region_lbN` and its own valueless `break` as `return 2 from …`. Its
//! plain `return`s still return from the enclosing function, as a region's
//! do. A loop contract's statements stay at the head of the body.

use super::exits::has_exit;
use super::handlers::new_function;
use crate::ast::*;
use crate::parser::capability::EXIT_UNWIND;
use crate::token::TType;

/// Rewrites every loop whose body leaves a region by a loop exit.
pub fn lower_loop_exits(ast: &mut Ast) {
    let mut next = 0;
    for f in 0..ast.functions.len() {
        if let Some(b) = ast.functions[f].body {
            walk(ast, b, f, &mut next);
        }
    }
}

fn kids(ast: &Ast, n: NodeId) -> Vec<NodeId> {
    let mut v = Vec::new();
    crate::clone::children(ast, n, |c| v.push(c));
    v
}

fn loop_body(ast: &Ast, n: NodeId) -> Option<NodeId> {
    match ast.nodes[n].kind {
        NodeKind::While { body, .. }
        | NodeKind::LoopExpr { body }
        | NodeKind::ForLoop { body, .. } => Some(body),
        _ => None,
    }
}

fn walk(ast: &mut Ast, n: NodeId, owner: FnId, next: &mut usize) {
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    if let Some(body) = loop_body(ast, n) {
        let (mut region_exit, mut valued) = (false, false);
        scan(ast, body, false, false, &mut region_exit, &mut valued);
        if region_exit && !valued {
            *next += 1;
            let lb = transform(ast, body, owner, *next);
            if let Some(b) = ast.functions[lb].body {
                walk(ast, b, lb, next);
            }
        }
    }
    for c in kids(ast, n) {
        walk(ast, c, owner, next);
    }
}

/// Whether the `with` at `n` lowers to a function: its handler unwinds, or
/// it is a catch region (already a `__region_` function by now).
fn unwinds(ast: &Ast, n: NodeId) -> bool {
    let NodeKind::WithExpr {
        handler_name,
        inline_members,
        is_inline,
        ..
    } = &ast.nodes[n].kind
    else {
        return false;
    };
    let members = match super::rows::named_handler(ast, handler_name).filter(|_| !is_inline) {
        Some(h) => &ast.handlers[h].members,
        None => inline_members,
    };
    members.iter().any(|m| has_exit(ast, m.body, EXIT_UNWIND))
}

fn is_region(ast: &Ast, f: FnId) -> bool {
    ast.functions[f].name.starts_with("__region_")
}

/// Finds the body's own loop exits: one inside a region (`region_exit`),
/// and any `break` with a value (`valued`), which this lowering leaves.
fn scan(
    ast: &Ast,
    n: NodeId,
    in_region: bool,
    in_block: bool,
    region_exit: &mut bool,
    valued: &mut bool,
) {
    match &ast.nodes[n].kind {
        NodeKind::Continue => *region_exit |= in_region,
        NodeKind::Break(v) if !in_block => {
            *valued |= v.is_some();
            *region_exit |= in_region;
        }
        NodeKind::While { .. }
        | NodeKind::LoopExpr { .. }
        | NodeKind::ForLoop { .. }
        | NodeKind::FunVal { .. } => {}
        NodeKind::EarlyBlock(b) => scan(ast, *b, in_region, true, region_exit, valued),
        NodeKind::FnDecl(f) => {
            if is_region(ast, *f)
                && let Some(b) = ast.functions[*f].body
            {
                scan(ast, b, true, in_block, region_exit, valued);
            }
        }
        NodeKind::WithExpr { body, .. } => {
            let r = in_region || unwinds(ast, n);
            scan(ast, *body, r, in_block, region_exit, valued);
        }
        _ => {
            for c in kids(ast, n) {
                scan(ast, c, in_region, in_block, region_exit, valued);
            }
        }
    }
}

/// The body's own `continue` and `break` as returns of 1 and 2 from `lb`.
fn rewrite(ast: &mut Ast, n: NodeId, in_block: bool, lb: &str) {
    let code = match &ast.nodes[n].kind {
        NodeKind::Continue => 1,
        NodeKind::Break(None) if !in_block => 2,
        NodeKind::While { .. }
        | NodeKind::LoopExpr { .. }
        | NodeKind::ForLoop { .. }
        | NodeKind::FunVal { .. } => return,
        NodeKind::EarlyBlock(b) => return rewrite(ast, *b, true, lb),
        NodeKind::FnDecl(f) => {
            if is_region(ast, *f)
                && let Some(b) = ast.functions[*f].body
            {
                rewrite(ast, b, in_block, lb);
            }
            return;
        }
        NodeKind::WithExpr { body, .. } => return rewrite(ast, *body, in_block, lb),
        _ => {
            for c in kids(ast, n) {
                rewrite(ast, c, in_block, lb);
            }
            return;
        }
    };
    let line = ast.nodes[n].line;
    let v = int(ast, code, line);
    ast.nodes[n].kind = NodeKind::Return {
        vals: vec![v],
        from: lb.to_string(),
        ns: String::new(),
    };
}

fn int(ast: &mut Ast, val: i64, line: crate::diag::Line) -> NodeId {
    let k = NodeKind::IntLit {
        val,
        attr: String::new(),
        is_uns: false,
    };
    ast.new_node(k, line)
}

fn ident(ast: &mut Ast, name: &str, line: crate::diag::Line) -> NodeId {
    let k = NodeKind::Ident {
        name: name.to_string(),
        ns: String::new(),
    };
    ast.new_node(k, line)
}

fn block(
    ast: &mut Ast,
    stmts: Vec<NodeId>,
    tail: Option<NodeId>,
    line: crate::diag::Line,
) -> NodeId {
    let k = NodeKind::Block {
        stmts,
        tail,
        broken_at: -1,
    };
    ast.new_node(k, line)
}

/// `if k == code { exit }`.
fn dispatch(ast: &mut Ast, k: &str, code: i64, exit: NodeKind, line: crate::diag::Line) -> NodeId {
    let lhs = ident(ast, k, line);
    let rhs = int(ast, code, line);
    let cond = ast.new_node(
        NodeKind::Binary {
            op: TType::Eq,
            lhs,
            rhs,
        },
        line,
    );
    let x = ast.new_node(exit, line);
    let then_b = block(ast, vec![x], None, line);
    let k = NodeKind::IfExpr {
        cond,
        then_b,
        else_b: None,
    };
    ast.new_node(k, line)
}

/// Makes the loop body at `body` the function `__region_lbK`; returns it.
fn transform(ast: &mut Ast, body: NodeId, owner: FnId, k: usize) -> FnId {
    let line = ast.nodes[body].line;
    let (mut stmts, tail) = match &ast.nodes[body].kind {
        NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
        _ => (vec![body], None),
    };
    let lead = stmts
        .iter()
        .take_while(|&&s| matches!(ast.nodes[s].kind, NodeKind::ContractStmt(_)))
        .count();
    let mut head: Vec<NodeId> = stmts.drain(..lead).collect();
    stmts.extend(tail);
    let name = format!("__region_lb{k}");
    let zero = int(ast, 0, line);
    let inner = block(ast, stmts, Some(zero), line);
    rewrite(ast, inner, false, &name);
    let i64t = ast.new_type(TypeKind::PrimInt(crate::token::IntStorage::I64), line);
    let mut sf = new_function(
        name.clone(),
        Vec::new(),
        vec![i64t],
        Some(inner),
        true,
        line,
    );
    sf.outer = Some(owner);
    let f = ast.functions.len();
    ast.functions.push(sf);
    head.push(ast.new_node(NodeKind::FnDecl(f), line));
    let kname = format!("__region_lbk{k}");
    let callee = ident(ast, &name, line);
    let call = ast.new_node(
        NodeKind::Call {
            callee,
            tyargs: Vec::new(),
            args: Vec::new(),
            trailing: None,
        },
        line,
    );
    head.push(ast.new_node(
        NodeKind::VarDecl {
            is_var: false,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![kname.clone()],
            ns: String::new(),
            ty: None,
            inits: vec![call],
            doc: String::new(),
        },
        line,
    ));
    head.push(dispatch(ast, &kname, 1, NodeKind::Continue, line));
    head.push(dispatch(ast, &kname, 2, NodeKind::Break(None), line));
    ast.nodes[body].kind = NodeKind::Block {
        stmts: head,
        tail: None,
        broken_at: -1,
    };
    f
}
