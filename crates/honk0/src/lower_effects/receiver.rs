//! A capability a function-value parameter's constraint names is handled by
//! the receiver around each call of the value (effects §3.4). honk0 binds
//! handlers statically, so for a block literal passed to such a receiver it
//! copies the receiver for that block, as a function nested where the call
//! is, with each call of the parameter replaced by the block's body: the
//! receiver's handlers then enclose it, and its captures still resolve.
//!
//! This applies to the shape honk0 can copy: a top-level receiver generic
//! over that one parameter, which calls the parameter by name and passes it
//! nowhere else; a block literal that may `return` is copied as a statement
//! of a function whose results are written (`receiver_return`), or as the
//! tail of its block when it is that call.

use crate::ast::*;
use crate::clone::{children, clone_tree};

/// The receiver's function, if `callee` names one: its only generic must be
/// a function-value parameter whose constraint names a capability.
fn receiver(ast: &Ast, callee: NodeId) -> Option<(FnId, String, Vec<String>)> {
    let NodeKind::Ident { name, ns } = &ast.nodes[callee].kind else {
        return None;
    };
    let (leaf, q_ns, _) = split_name(name, ns);
    let fs = ast.find_ns(q_ns)?.function_map.get(leaf)?;
    let [f] = fs[..] else { return None };
    let sf = &ast.functions[f];
    if sf.is_nested || sf.generics.len() != 1 {
        return None;
    }
    let g = &sf.generics[0];
    let t = g.bound?;
    if !matches!(ast.types[t].kind, TypeKind::Fn { .. }) || ast.types[t].effects.is_empty() {
        return None;
    }
    let effects = ast.types[t]
        .effects
        .iter()
        .map(|e| super::effect_qname(ast, &e.name, &e.ns))
        .collect();
    Some((f, g.name.clone(), effects))
}

/// Whether `n` names `g` other than as the callee of a call, or returns.
fn escapes(ast: &Ast, n: NodeId, g: &str) -> bool {
    match &ast.nodes[n].kind {
        NodeKind::Call { callee, args, .. } if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == g) =>
        {
            return args.iter().any(|&a| escapes(ast, a, g));
        }
        NodeKind::Ident { name, .. } if name == g => return true,
        _ => {}
    }
    let mut found = false;
    children(ast, n, |c| found |= escapes(ast, c, g));
    found
}

/// The value counts of the returns in `n` (not in nested functions).
fn returns(ast: &Ast, n: NodeId, out: &mut Vec<usize>) {
    if let NodeKind::Return { vals, .. } = &ast.nodes[n].kind {
        out.push(vals.len());
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return;
    }
    children(ast, n, |c| returns(ast, c, out));
}

/// Whether a `with` in `n` handling one of `effects` encloses a call of `g`.
fn handles_around(ast: &Ast, n: NodeId, g: &str, effects: &[String], inside: bool) -> bool {
    let inside = inside || super::rows::with_effect(ast, n).is_some_and(|e| effects.contains(&e));
    if let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
        && matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == g)
        && inside
    {
        return true;
    }
    let mut found = false;
    children(ast, n, |c| {
        found |= handles_around(ast, c, g, effects, inside)
    });
    found
}

/// Replaces each call of `g` in `n` with the block's body, its parameters
/// bound to the call's arguments.
fn inline_calls(ast: &mut Ast, n: NodeId, g: &str, params: &[Param], body: NodeId) {
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        inline_calls(ast, c, g, params, body);
    }
    let NodeKind::Call { callee, args, .. } = ast.nodes[n].kind.clone() else {
        return;
    };
    if !matches!(&ast.nodes[callee].kind, NodeKind::Ident { name, .. } if name == g) {
        return;
    }
    let line = ast.nodes[n].line;
    let mut stmts = Vec::new();
    for (p, a) in params.iter().zip(args) {
        stmts.push(ast.new_node(
            NodeKind::VarDecl {
                is_var: false,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![p.name.clone()],
                ns: String::new(),
                ty: p.ty,
                inits: vec![a],
                doc: String::new(),
            },
            line,
        ));
    }
    let b = clone_tree(ast, body);
    ast.nodes[n].kind = NodeKind::Block {
        stmts,
        tail: Some(b),
        broken_at: -1,
    };
}

pub fn copy_receivers(ast: &mut Ast) {
    let mut next = 0;
    for blk in 0..ast.nodes.len() {
        let NodeKind::Block { stmts, tail, .. } = ast.nodes[blk].kind.clone() else {
            continue;
        };
        let mut i = 0;
        let (mut stmts, mut tail) = (stmts, tail);
        // The statements, then the tail (the copy goes before it).
        while i <= stmts.len() {
            let Some(at) = stmts
                .get(i)
                .copied()
                .or(if i == stmts.len() { tail } else { None })
            else {
                break;
            };
            let mut found = None;
            find_call(ast, at, &mut found);
            let Some((call, f, g, fv)) = found else {
                i += 1;
                continue;
            };
            let NodeKind::FunVal { params, body, .. } = ast.nodes[fv].kind.clone() else {
                i += 1;
                continue;
            };
            // A block that may return from its function: as a statement of
            // that function, whose results are written.
            let mut escape = None;
            let mut counts = Vec::new();
            returns(ast, body, &mut counts);
            if !counts.is_empty() {
                let ef = super::receiver_return::enclosing_fn(ast, ast.nodes[call].line);
                // (Each return gives the function's results, or one call
                // giving them all.)
                let rets = ef.map(|ef| ast.functions[ef].rets.clone()).filter(|r| {
                    counts
                        .iter()
                        .all(|&k| k == r.len() || (k == 1 && r.len() > 1))
                });
                // (A tail that is the call itself becomes a statement, its
                // value, if it has one, named for the tail.)
                let nrets = ast.functions[f].rets.len();
                let as_stmt = i < stmts.len() || (at == call && nrets <= 1);
                let (Some(rets), true) = (rets, as_stmt) else {
                    i += 1;
                    continue;
                };
                if i == stmts.len() {
                    let line = ast.nodes[call].line;
                    let name = format!("__fv_tail{}", next + 1);
                    stmts.push(if nrets == 0 {
                        call
                    } else {
                        super::receiver_return::let_decl(ast, &name, call, line)
                    });
                    tail = (nrets > 0).then(|| super::receiver_return::ident(ast, &name, line));
                }
                escape = Some((
                    super::receiver_return::Escape {
                        flag: format!("__fv_returned{}", next + 1),
                        values: (0..rets.len())
                            .map(|k| format!("__fv_value{}_{k}", next + 1))
                            .collect(),
                        copy_ret: ast.functions[f].rets.clone(),
                    },
                    rets,
                ));
            }
            let body = match &escape {
                Some((e, _)) => {
                    let b = clone_tree(ast, body);
                    super::receiver_return::rewrite_returns(ast, b, e);
                    b
                }
                None => body,
            };
            next += 1;
            let line = ast.nodes[call].line;
            let (copied, c) = crate::clone::clone_fn(ast, f, line);
            let name = format!("{}__fv{next}", ast.functions[f].name);
            let sf = &mut ast.functions[c];
            sf.name = name.clone();
            sf.qname = name.clone();
            sf.ns = String::new();
            sf.is_nested = true;
            sf.is_pub = false;
            sf.generics.clear();
            sf.specs.clear();
            if let Some(b) = sf.body {
                inline_calls(ast, b, &g, &params, body);
            }
            if let NodeKind::Call {
                callee,
                trailing,
                tyargs,
                ..
            } = &mut ast.nodes[call].kind
            {
                *trailing = None;
                tyargs.clear();
                let callee = *callee;
                ast.nodes[callee].kind = NodeKind::Ident {
                    name,
                    ns: String::new(),
                };
            }
            stmts.insert(i, copied);
            i += 2;
            if let Some((e, ret)) = escape {
                let line = ast.nodes[call].line;
                let (decls, check) = super::receiver_return::around_call(ast, &e, &ret, line);
                stmts.insert(i, check);
                let n = decls.len();
                for (k, d) in decls.into_iter().enumerate() {
                    stmts.insert(i - 2 + k, d);
                }
                i += 1 + n;
            }
        }
        if let NodeKind::Block {
            stmts: s, tail: t, ..
        } = &mut ast.nodes[blk].kind
        {
            (*s, *t) = (stmts, tail);
        }
    }
}

/// The first call in statement `n` (not in nested functions) passing a block
/// literal to a receiver that handles its constraint's capability.
fn find_call(ast: &Ast, n: NodeId, out: &mut Option<(NodeId, FnId, String, NodeId)>) {
    if out.is_some() || matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    if let NodeKind::Call {
        callee,
        trailing: Some(fv),
        args,
        ..
    } = &ast.nodes[n].kind
        && args.is_empty()
        && matches!(ast.nodes[*fv].kind, NodeKind::FunVal { .. })
        && let Some((f, g, effects)) = receiver(ast, *callee)
        && let Some(body) = ast.functions[f].body
        && !escapes(ast, body, &g)
        && handles_around(ast, body, &g, &effects, false)
    {
        *out = Some((n, f, g, *fv));
        return;
    }
    children(ast, n, |c| find_call(ast, c, out));
}
