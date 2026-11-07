//! Global initializers are evaluated at compile time (language §11.1).
//! honk0 still initializes globals when a program starts, so it checks them
//! by generating the program and running its initialization alone under
//! libtcc (`gs_eval_globals_entry`), also for a program that itself runs
//! natively: an initializer that aborts, fails a check, or changes an atomic
//! is a compile error at that initializer.

use std::path::Path;

use crate::ast::*;
use crate::diag::Diagnostic;

const CHECK: [&str; 9] = [
    "", "index", "range", "capacity", "overflow", "divide", "convert", "stack", "contract",
];

/// Runs the program's initializers; reports the first that fails. Only a
/// program some global initializer of which may fail needs the run.
pub fn eval_global_initializers(path: &Path, src: &str, ast: &mut Ast) {
    let may_fail = ast.surface.global_inits.values().any(|&(_, c)| c);
    if !may_fail || ast.main_function().is_none() {
        return;
    }
    let Ok(jit_c) = crate::exec::jit_c_for(path, src, ast) else {
        return;
    };
    let Ok(Some((g, msg, kind))) = crate::jit::eval_globals(&jit_c, path) else {
        return;
    };
    let (Some(NodeKind::VarDecl { names, .. }), Some(&(at, _))) = (
        ast.nodes.get(g).map(|n| &n.kind),
        ast.surface.global_inits.get(&g),
    ) else {
        return;
    };
    let name = names[0].clone();
    let why = match CHECK.get(kind as usize).filter(|k| !k.is_empty()) {
        Some(k) => format!("fails Check::{k}"),
        None if msg.starts_with("changes the atomic") => msg,
        None => format!("aborts: {msg}"),
    };
    let text = format!("evaluating the initializer of {name} {why}");
    ast.diagnostics.clear();
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, text));
}
