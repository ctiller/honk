//! Effects lowered before typechecking (effects §3): rows inferred and
//! bounded, handlers bound statically, and the default handlers installed.

mod bounds;
mod checks;
mod defaults;
mod handlers;
mod lower;
mod rows;

pub use checks::*;

use crate::ast::{Ast, NodeKind};

pub fn lower_effects(ast: &mut Ast) {
    if check_continuation_multi_shot(ast) {
        return;
    }
    let mut rows = rows::Rows::new(ast);
    if bounds::check_default_handlers(ast, &rows) {
        return;
    }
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
