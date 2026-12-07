//! Default handlers (effects §3.6): an operation no `with` handles reaches
//! the default handler installed where its entry point starts. Default
//! handlers take no parameters and keep no state, so installing one at every
//! entry point is calling its operation directly where it is performed.

use std::collections::HashMap;

use super::handlers::op_function;
use super::rows::*;
use crate::ast::*;

/// Rewrites `print(args...)` at `n` into one `target(str(args..., "\n"))`
/// (effects §3.5).
pub fn print_to(ast: &mut Ast, n: NodeId, target: &str) {
    let NodeKind::Call { args, .. } = ast.nodes[n].kind.clone() else {
        return;
    };
    let line = ast.nodes[n].line;
    let mut text_args = args;
    let nl = NodeKind::StrLit {
        val: b"\n".to_vec(),
        multiline: false,
    };
    text_args.push(ast.new_node(nl, line));
    let ident = |name: &str| NodeKind::Ident {
        name: name.to_string(),
        ns: String::new(),
    };
    let str_fn = ast.new_node(ident("str"), line);
    let text = ast.new_node(
        NodeKind::Call {
            callee: str_fn,
            tyargs: Vec::new(),
            args: text_args,
            trailing: None,
        },
        line,
    );
    if let Some(fns) = ast.surface.render_copies.get(&n).cloned() {
        ast.surface.render_copies.insert(text, fns);
    }
    let var = format!("__honk_line_{n}");
    let decl = ast.new_node(
        NodeKind::VarDecl {
            is_var: false,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![var.clone()],
            ns: String::new(),
            ty: None,
            inits: vec![text],
            doc: String::new(),
        },
        line,
    );
    let op = ast.new_node(ident(target), line);
    let arg = ast.new_node(ident(&var), line);
    let call = ast.new_node(
        NodeKind::Call {
            callee: op,
            tyargs: Vec::new(),
            args: vec![arg],
            trailing: None,
        },
        line,
    );
    ast.nodes[n].kind = NodeKind::Block {
        stmts: vec![decl, call],
        tail: None,
        broken_at: -1,
    };
}

/// Sends every operation no handler took to its effect's default handler.
pub fn install_defaults(ast: &mut Ast, rows: &Rows) {
    let mut defaults: HashMap<String, HandlerId> = HashMap::new();
    for h in 0..ast.handlers.len() {
        if ast.handlers[h].is_default {
            defaults.insert(effect_qname(ast, &ast.handlers[h].effect_name, ""), h);
        }
    }
    let mut made: HashMap<(String, String), String> = HashMap::new();
    for n in 0..ast.nodes.len() {
        let NodeKind::Call { callee, .. } = ast.nodes[n].kind else {
            continue;
        };
        let NodeKind::Ident { name, ns } = &ast.nodes[callee].kind else {
            continue;
        };
        let (leaf, q_ns, qualified) = split_name(name, ns);
        if !qualified || q_ns.is_empty() {
            continue;
        }
        let e = effect_qname(ast, q_ns, "");
        let Some(&h) = defaults.get(&e) else {
            continue;
        };
        let key = (e.clone(), leaf.to_string());
        let target = match made.get(&key) {
            Some(t) => t.clone(),
            None => {
                let Some(m) = ast.handlers[h]
                    .members
                    .iter()
                    .find(|m| m.name == leaf)
                    .cloned()
                else {
                    // A member without a default (effects §3.6).
                    let l = ast.nodes[n].line;
                    let msg = format!(
                        "entry point main leaves {e}::{leaf} unhandled, and it has no default"
                    );
                    ast.report(crate::diag::Diagnostic::new(l.file_idx, l.line, l.col, msg));
                    return;
                };
                let target = format!("__honk_default_{e}_{leaf}");
                let eff = rows.effects.get(&e).copied();
                let f = op_function(ast, eff, &[], &m, target.clone(), true, "main");
                ast.functions[f].line = ast.handlers[h].line;
                ast.ns_mut("")
                    .function_map
                    .entry(target.clone())
                    .or_default()
                    .push(f);
                let decl = ast.new_node(NodeKind::FnDecl(f), m.line);
                ast.topdecls.push(decl);
                made.insert(key, target.clone());
                target
            }
        };
        ast.nodes[callee].kind = NodeKind::Ident {
            name: target,
            ns: String::new(),
        };
    }
}

/// Whether only handled copies of top-level function `f` run: its row holds
/// an effect no entry point admits, whose own operations no handler could
/// take. Handler lowering skips such a function (lower.rs): lowering its
/// body would copy, for each `with` in it, callees for code that never runs.
pub fn only_copies_run(ast: &Ast, rows: &Rows, f: FnId) -> bool {
    let sf = &ast.functions[f];
    !sf.is_nested
        && !sf.is_extern
        && rows.rows.get(f).is_some_and(|r| {
            r.keys()
                .any(|e| e != FOREIGN && e != THREAD && !rows.is_platform(ast, e))
        })
}

/// Drops the functions only handled copies of which run: those whose row
/// holds an effect no entry point admits, whose own operations no handler
/// could take.
pub fn drop_handled_originals(ast: &mut Ast, rows: &Rows) {
    let n = rows.rows.len().min(ast.functions.len());
    let dead: Vec<bool> = (0..n).map(|f| only_copies_run(ast, rows, f)).collect();
    if !dead.iter().any(|&d| d) {
        return;
    }
    ast.topdecls.retain(|&d| match ast.nodes[d].kind {
        NodeKind::FnDecl(f) => !dead.get(f).copied().unwrap_or(false),
        _ => true,
    });
    for t in ast.namespaces.values_mut() {
        for fns in t.function_map.values_mut() {
            fns.retain(|&f| !dead.get(f).copied().unwrap_or(false));
        }
        t.function_map.retain(|_, fns| !fns.is_empty());
    }
    for (f, &d) in dead.iter().enumerate() {
        if d {
            ast.functions[f].broken = true;
            ast.functions[f].broken_sig = true;
        }
    }
}
