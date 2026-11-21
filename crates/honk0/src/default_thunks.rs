//! Recursive parameter defaults (language §7.1, §7.8).
//!
//! A call that omits an argument evaluates the parameter's default there, so
//! the checker writes the default out at each such call. A default that
//! leads, through calls omitting arguments, to a call omitting the same
//! parameter again would be written out without end. Each default that can
//! do so gets a function returning its value: where its own default is
//! already being written out, the call takes that function's call as the
//! argument, and recursion runs through it as through any call.

use std::collections::HashSet;

use crate::ast::*;
use crate::clone::{children, clone_tree};

/// The defaults of top-level functions that can reach their own parameter
/// again through calls omitting arguments (by name, every overload), each
/// with its function, recorded in `surface.default_thunks`. A generic
/// function's is generic over its type parameters, which a call omitting
/// the argument binds (§7.1).
pub fn add(ast: &mut Ast) {
    let n = ast.functions.len();
    for f in 0..n {
        let sf = &ast.functions[f];
        if sf.is_nested || sf.is_extern || sf.broken_sig || sf.generics.iter().any(|g| g.braced) {
            continue;
        }
        for i in 0..sf.params.len() {
            let p = &ast.functions[f].params[i];
            if p.default_val.is_some() && p.ty.is_some() && reaches_itself(ast, f, i) {
                thunk(ast, f, i);
            }
        }
    }
}

fn reaches_itself(ast: &Ast, f: FnId, i: usize) -> bool {
    let mut seen = HashSet::new();
    let mut stack = vec![(f, i)];
    while let Some((g, j)) = stack.pop() {
        let Some(d) = ast.functions[g].params[j].default_val else {
            continue;
        };
        let mut calls = Vec::new();
        omitting_calls(ast, d, &mut calls);
        for (h, k) in calls {
            if (h, k) == (f, i) {
                return true;
            }
            if seen.insert((h, k)) {
                stack.push((h, k));
            }
        }
    }
    false
}

/// Every default a call under `n` may leave to its callee.
fn omitting_calls(ast: &Ast, n: NodeId, out: &mut Vec<(FnId, usize)>) {
    if let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind
        && let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind
    {
        let std = ast.std_at(ast.nodes[n].line);
        for &h in ast.lookup_functions_in(name, ns, std) {
            let params = &ast.functions[h].params;
            for (k, p) in params.iter().enumerate().skip(args.len()) {
                if p.default_val.is_some() {
                    out.push((h, k));
                }
            }
        }
    }
    children(ast, n, |c| omitting_calls(ast, c, out));
}

/// `fn f#default<i><G...>() -> T { <default> }` beside `f` (with `f`'s type
/// parameters `G`), recursive by nature.
fn thunk(ast: &mut Ast, f: FnId, i: usize) {
    let sf = ast.functions[f].clone();
    let p = &sf.params[i];
    let (def, ty) = (p.default_val.unwrap(), p.ty.unwrap());
    let line = ast.nodes[def].line;
    let value = clone_tree(ast, def);
    let body = ast.new_node(
        NodeKind::Block {
            stmts: Vec::new(),
            tail: Some(value),
            broken_at: -1,
        },
        line,
    );
    let mut tw = sf.clone();
    tw.name = format!("{}#default{i}", sf.name);
    tw.qname = Ast::qualified_name(&sf.ns, &tw.name);
    tw.cname = String::new();
    tw.dylib = String::new();
    (tw.is_pub, tw.is_extern, tw.is_export, tw.is_rec) = (false, false, false, true);
    (tw.is_thread, tw.is_property, tw.is_by_only) = (false, false, false);
    tw.has_effect_row = false;
    tw.effects.clear();
    tw.contracts.clear();
    tw.by_block = None;
    tw.params.clear();
    tw.has_rets = true;
    tw.rets = vec![ty];
    tw.body = Some(body);
    tw.specs.clear();
    tw.line = line;
    tw.name_at = line;
    let fid = ast.functions.len();
    ast.functions.push(tw.clone());
    let decl = ast.new_node(NodeKind::FnDecl(fid), line);
    ast.topdecls.push(decl);
    if let Some(n) = ast.namespaces.get_mut(&sf.ns) {
        n.function_map.entry(tw.name).or_default().push(fid);
    }
    ast.surface.default_thunks.insert((f, i), fid);
}
