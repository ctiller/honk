//! Global initializers are evaluated at compile time (language §11.1).
//! honk0 still initializes globals when a program starts, so it checks them
//! by generating the program and running its initialization alone under
//! libtcc (`gs_eval_globals_entry`), also for a program that itself runs
//! natively: an initializer that aborts, fails a check, or changes an atomic
//! is a compile error at that initializer.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ast::*;
use crate::diag::Diagnostic;

/// The native-stack budget in bytes that global initializers run under,
/// at compile time and so when the program starts (language §11.1; tools
/// §7.1's `--init-stack`).
static INIT_STACK: AtomicU64 = AtomicU64::new(8 << 20);

pub fn init_stack() -> u64 {
    INIT_STACK.load(Ordering::Relaxed)
}

pub fn set_init_stack(bytes: u64) {
    INIT_STACK.store(bytes, Ordering::Relaxed);
}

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
    let Ok(Some(failure)) = crate::jit::eval_globals(&jit_c, path) else {
        return;
    };
    let crate::jit::GlobalFailure {
        global: g,
        message: msg,
        kind,
        site,
    } = failure;
    let (Some(NodeKind::VarDecl { names, .. }), Some(&(at, _))) = (
        ast.nodes.get(g).map(|n| &n.kind),
        ast.surface.global_inits.get(&g),
    ) else {
        return;
    };
    if kind == 5
        && site > 0
        && let Some(node) = ast.nodes.get((site - 1) as usize)
        && node.constant_zero_divisor
        && matches!(
            node.kind,
            NodeKind::Binary {
                op: crate::token::TType::Div | crate::token::TType::Mod,
                ..
            }
        )
    {
        let (at, _) = crate::clone::loc_of_node(ast, (site - 1) as usize);
        ast.diagnostics.clear();
        ast.report(Diagnostic::new(
            at.file_idx,
            at.line,
            at.col,
            "constant division by zero",
        ));
        return;
    }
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

/// Fills in each embed_file call whose path a global constant computes
/// (language §12): the program's initialization runs alone, as above, and
/// the file the value names is read. An initializer that fails is reported
/// as `eval_global_initializers` reports it.
pub fn resolve_embed_paths(path: &Path, src: &str, ast: &mut Ast) {
    if ast.embed_paths.is_empty() || !ast.diagnostics.is_empty() {
        return;
    }
    let n = ast.embed_paths.len();
    let values = crate::exec::jit_c_for(path, src, ast)
        .and_then(|c| crate::jit::eval_paths(&c, path, n))
        .ok()
        .flatten();
    let mut calls = Vec::new();
    for (id, node) in ast.nodes.iter().enumerate() {
        if let Some(d) = node.call_info.as_ref().and_then(|ci| ci.embedded_path) {
            calls.push((id, d));
        }
    }
    let Some(values) = values else {
        eval_global_initializers(path, src, ast);
        if ast.diagnostics.is_empty()
            && let Some(&(c, _)) = calls.first()
        {
            let at = ast.nodes[c].line;
            ast.report(Diagnostic::new(
                at.file_idx,
                at.line,
                at.col,
                "embed_file: cannot evaluate its path",
            ));
        }
        return;
    };
    for (c, d) in calls {
        let at = ast.nodes[c].line;
        let k = ast.embed_paths.iter().position(|&v| v == d).unwrap_or(0);
        let from = ast
            .sources
            .get(at.file_idx)
            .map(|s| s.0.clone())
            .unwrap_or_default();
        let file = crate::typecheck::builtins_render::embedded_file_path(
            &from,
            &String::from_utf8_lossy(&values[k]),
        );
        match crate::typecheck::builtins_render::read_embedded(ast, &file) {
            Some(bytes) => {
                if let Some(ci) = ast.nodes[c].call_info.as_mut() {
                    ci.embedded_blob = Some(bytes);
                    ci.embedded_path = None;
                }
            }
            None => {
                let text = format!("embed_file: cannot open {file}");
                ast.report(Diagnostic::new(at.file_idx, at.line, at.col, text));
                return;
            }
        }
    }
    ast.embed_paths.clear();
}
