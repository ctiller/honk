//! Effects lowered before typechecking (effects §3): rows inferred and
//! bounded, handlers bound statically, and the default handlers installed.

mod bound_before;
mod bounds;
mod catch;
mod checks;
mod completeness;
mod default_sites;
mod defaults;
mod excl_touch;
mod exits;
mod freeze;
mod global_bindings;
pub(crate) use global_bindings::bind_globals as bind_source_names;
mod handlers;
mod index_pools;
mod loop_exits;
mod lower;
mod placement;
mod receiver;
mod receiver_return;
mod rows;
mod surface_checks;

pub use checks::*;
pub use lower::retarget_returns;
pub use rows::{effect_qname, named_handler};

use crate::ast::{Ast, NodeKind, split_name};

pub fn lower_effects(ast: &mut Ast) {
    if crate::ast::scopes::check_qualifiers(ast)
        || print_without_os(ast)
        || surface_checks::check_surface(ast)
        || freeze::check_freezing(ast)
    {
        return;
    }
    global_bindings::bind_globals(ast);
    receiver::copy_receivers(ast);
    note_bare_rows(ast);
    exits::bind_return_targets(ast);
    crate::instances::lower_instances(ast);
    crate::ast::surface::lower_atomics(ast);
    crate::ast::programs::lower_programs(ast);
    crate::ast::programs::lower_unit_inits(ast);
    crate::ast::surface::expand_groups(ast);
    exits::lower_become(ast);
    catch::lower_catches(ast);
    loop_exits::lower_loop_exits(ast);
    if checks::check_excl_results(ast) {
        return;
    }
    let mut rows = rows::Rows::new(ast);
    let has_with = ast
        .nodes
        .iter()
        .any(|n| matches!(n.kind, NodeKind::WithExpr { .. }));
    let dump = std::env::var_os("HONK0_DUMP_MAIN_ROW").is_some();
    if has_with || bounds::may_exceed(ast) || dump {
        rows.analyze(ast);
        if dump {
            dump_main_row(ast, &rows);
        }
        if bounds::check_bounds(ast, &rows) {
            return;
        }
    }
    if has_with {
        lower::Lowerer::new(ast, &mut rows).run();
    }
    defaults::install_defaults(ast, &rows);
    defaults::drop_handled_originals(ast, &rows);
    keep_written_rows(ast);
    for sf in &mut ast.functions {
        sf.effects.clear();
        sf.has_effect_row = false;
    }
    ast.topdecls.retain(|&n| {
        !matches!(
            ast.nodes[n].kind,
            NodeKind::EffectDecl(_) | NodeKind::HandlerDecl(_)
        )
    });
}

/// Migration aid: prints the inferred row of the global `main` to stderr.
fn dump_main_row(ast: &Ast, rows: &rows::Rows) {
    let mains: Vec<usize> = (0..ast.functions.len())
        .filter(|&f| {
            let sf = &ast.functions[f];
            sf.name == "main" && sf.ns.is_empty() && !sf.is_nested
        })
        .collect();
    let row = rows.row_of(&mains);
    let names: Vec<&str> = row.keys().map(String::as_str).collect();
    eprintln!("MAIN_ROW: {}", names.join(","));
    let mut others: Vec<usize> = bounds::workers(ast, rows).into_iter().collect();
    others.extend((0..ast.functions.len()).filter(|&f| ast.functions[f].is_export));
    others.sort();
    others.dedup();
    for f in others {
        let row = rows.row_of(&[f]);
        let names: Vec<&str> = row.keys().map(String::as_str).collect();
        eprintln!("ENTRY_ROW {}: {}", ast.functions[f].name, names.join(","));
    }
}

/// `print` is os's (effects §3.5): without os, and with no function of the
/// program's own by that name, a call of it names nothing.
fn print_without_os(ast: &mut Ast) -> bool {
    if ast
        .find_ns("")
        .is_some_and(|t| t.effect_map.contains_key("Stdio") || t.function_map.contains_key("print"))
    {
        return false;
    }
    // A local, parameter, generic or nested function named print in scope
    // shadows it (language §7.5).
    let shadowed = |n: crate::ast::NodeId| {
        let ctx = receiver_return::enclosing_fn(ast, ast.nodes[n].line);
        let mut c = ctx;
        while let Some(f) = c {
            let nested = ast
                .functions
                .iter()
                .any(|g| g.is_nested && g.name == "print" && g.outer == Some(f));
            if nested {
                return true;
            }
            c = ast.functions[f].outer;
        }
        rows::locals_of(ast, ctx).contains("print")
    };
    let at = (0..ast.nodes.len()).find(|&n| {
        matches!(&ast.nodes[n].kind, NodeKind::Call { callee, .. }
            if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, ns } if name == "print" && ns.is_empty()))
            && !shadowed(n)
    });
    let Some(n) = at else {
        return false;
    };
    let l = ast.nodes[n].line;
    ast.report(crate::diag::Diagnostic::new(
        l.file_idx,
        l.line,
        l.col,
        "unknown function: print".to_string(),
    ));
    true
}

/// Records the generic capability instantiations each written row names,
/// which typechecking compares a body's instantiations against (§3.1).
fn keep_written_rows(ast: &mut Ast) {
    for f in 0..ast.functions.len() {
        let sf = &ast.functions[f];
        if !(sf.has_effect_row || sf.is_pub) {
            continue;
        }
        let row: Vec<(String, Vec<crate::ast::TypeId>)> = sf
            .effects
            .iter()
            .filter(|e| !e.args.is_empty())
            .map(|e| (effect_qname(ast, &e.name, &e.ns), e.args.clone()))
            .collect();
        if !row.is_empty() {
            ast.surface.written_rows.insert(f, row);
        }
    }
}

/// Records the capabilities each function's row names bare (effects §3.7),
/// which diagnostics about the storage it reaches use.
fn note_bare_rows(ast: &mut Ast) {
    for f in 0..ast.functions.len() {
        let sf = &ast.functions[f];
        let bare: Vec<String> = sf
            .effects
            .iter()
            .filter(|e| !sf.generics.iter().any(|g| g.name == e.name))
            .filter(|e| {
                let (leaf, q_ns, _) = split_name(&e.name, &e.ns);
                ast.find_ns(q_ns)
                    .is_some_and(|t| t.effect_map.contains_key(leaf))
            })
            .map(|e| split_name(&e.name, &e.ns).0.to_string())
            .collect();
        if !bare.is_empty() {
            let name = sf.name.clone();
            ast.surface.bare_rows.entry(name).or_default().extend(bare);
        }
    }
}
