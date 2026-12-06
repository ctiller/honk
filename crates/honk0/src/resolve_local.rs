//! Bind block-local type uses before resolving namespace-level type names.
use std::collections::HashMap;

use crate::ast::{Ast, NodeId, NodeKind, TypeKind};
use crate::diag::Line;

struct Binding {
    block: Line,
    start: Line,
    end: Line,
    table: String,
}

fn position(at: Line) -> (usize, usize) {
    (at.line, at.col)
}

/// Local declarations retain their source names and nominal identities. A
/// private lookup table distinguishes each declaration from namespace names
/// and identically named declarations in other blocks.
pub fn bind(ast: &mut Ast) {
    let mut bindings: HashMap<usize, HashMap<String, Vec<Binding>>> = HashMap::new();
    for block in 0..ast.nodes.len() {
        let NodeKind::Block { stmts, .. } = &ast.nodes[block].kind else {
            continue;
        };
        let stmts = stmts.clone();
        for (i, &node) in stmts.iter().enumerate() {
            let name = match ast.nodes[node].kind {
                NodeKind::StructDecl(s) => ast.structs[s].name.clone(),
                NodeKind::EnumDecl(e) => ast.enums[e].name.clone(),
                NodeKind::AliasDecl(a) => ast.aliases[a].name.clone(),
                _ => continue,
            };
            let block_at = ast.nodes[block].line;
            let delayed = stmts[..i].iter().any(|&s| {
                matches!(&ast.nodes[s].kind, NodeKind::VarDecl { names, .. }
                    if names.contains(&name))
            });
            let start = if delayed {
                ast.nodes[node].line
            } else {
                block_at
            };
            let table = format!("\u{0}block-type:{node}");
            insert(ast, node, &table, &name);
            bindings
                .entry(block_at.file_idx)
                .or_default()
                .entry(name)
                .or_default()
                .push(Binding {
                    block: block_at,
                    start,
                    end: ast.nodes[block].end,
                    table,
                });
        }
    }
    let lookup = |name: &str, at: Line| -> Option<&str> {
        if name.contains("::") {
            return None;
        }
        bindings
            .get(&at.file_idx)?
            .get(name)?
            .iter()
            .filter(|b| position(b.start) <= position(at) && position(at) <= position(b.end))
            .max_by_key(|b| (position(b.block), std::cmp::Reverse(position(b.end))))
            .map(|b| b.table.as_str())
    };
    for t in 0..ast.types.len() {
        let at = ast.types[t].line;
        if crate::resolve::written_qualified(ast, at) {
            continue;
        }
        if let TypeKind::Unresolved {
            name,
            ns,
            expansion_binding: 0,
            ..
        } = &mut ast.types[t].kind
            && let Some(table) = lookup(name, at)
        {
            *ns = table.to_string();
        }
    }
    // Payload-free enum variants and type-name expressions also look up a
    // name. Local variables and generic parameters retain their existing
    // precedence in the typechecker; explicit qualification bypasses this.
    for n in 0..ast.nodes.len() {
        let at = ast.nodes[n].line;
        if ast.nodes[n].expansion_binding != 0 || crate::resolve::written_qualified(ast, at) {
            continue;
        }
        if let NodeKind::Ident { name, ns } = &mut ast.nodes[n].kind
            && let Some(table) = lookup(name, at)
        {
            *ns = table.to_string();
        }
    }
}

fn insert(ast: &mut Ast, node: NodeId, table: &str, name: &str) {
    match ast.nodes[node].kind {
        NodeKind::StructDecl(s) => {
            ast.ns_mut(table).struct_map.insert(name.to_string(), s);
        }
        NodeKind::EnumDecl(e) => {
            ast.ns_mut(table).enum_map.insert(name.to_string(), e);
        }
        NodeKind::AliasDecl(a) => {
            ast.ns_mut(table).alias_map.insert(name.to_string(), a);
        }
        _ => unreachable!(),
    }
}
