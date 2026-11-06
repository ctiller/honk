//! The rows' bounds (effects §3.1, §3.5, §3.6): a written row bounds its
//! function, an entry point's row holds only platform effects, `Thread` and
//! `Foreign`, and a default handler, declared only for a platform effect and
//! at most once, performs only `Foreign`.

use std::collections::HashSet;

use super::rows::*;
use crate::ast::*;
use crate::diag::{Diagnostic, Line};

fn report(ast: &mut Ast, line: Line, end: Line, message: String) {
    ast.report(Diagnostic {
        file_idx: line.file_idx,
        line: line.line,
        col: line.col,
        end_line: end.line,
        end_col: end.col,
        message,
        ..Default::default()
    });
}

/// Checks the default handler declarations; true if one is wrong.
pub fn check_default_handlers(ast: &mut Ast, rows: &Rows) -> bool {
    let mut seen: HashSet<String> = HashSet::new();
    let mut order: Vec<HandlerId> = (0..ast.handlers.len())
        .filter(|&h| ast.handlers[h].is_default)
        .collect();
    // The prelude's come first, so that a program's own is the one reported.
    order.sort_by_key(|&h| ast.prelude_file != Some(ast.handlers[h].line.file_idx));
    for h in order {
        let (line, end) = (ast.handlers[h].line, ast.handlers[h].end);
        let e = effect_qname(ast, &ast.handlers[h].effect_name, "");
        let message = if !rows.is_platform(ast, &e) {
            format!("a default handler is declared only for a platform effect, and {e} is not one")
        } else if !seen.insert(e.clone()) {
            format!("{e} already has a default handler")
        } else if !ast.handlers[h].params.is_empty() {
            format!(
                "the default handler {} takes no parameters",
                ast.handlers[h].name
            )
        } else {
            continue;
        };
        report(ast, line, end, message);
        return true;
    }
    false
}

/// Whether a row could exceed its bound: some row is written, or some
/// effect is not the prelude's, or some default handler is the program's.
pub fn may_exceed(ast: &Ast) -> bool {
    let theirs = |l: Line| ast.prelude_file != Some(l.file_idx);
    ast.effects.iter().any(|e| theirs(e.line))
        || ast.handlers.iter().any(|h| h.is_default && theirs(h.line))
        || ast
            .functions
            .iter()
            .any(|f| !f.is_extern && (f.has_effect_row || f.is_pub))
}

/// The functions `thread_spawn` and `thread_spawn_contained` start.
pub(super) fn workers(ast: &Ast, rows: &Rows) -> HashSet<FnId> {
    let mut out = HashSet::new();
    let mut scan = |sites: &[Site]| {
        for s in sites {
            if let SiteKind::Effect(e, _) = &s.kind
                && e == THREAD
                && s.what.starts_with("thread_spawn")
                && let NodeKind::Call { args, .. } = &ast.nodes[s.node].kind
                && let Some(&a) = args.first()
                && let NodeKind::Ident { name, ns } = &ast.nodes[a].kind
                && let Callee::Fns(fns) = rows.resolve(ast, None, name, ns)
            {
                out.extend(fns);
            }
        }
    };
    for s in &rows.sites {
        scan(s);
    }
    scan(&rows.global_sites);
    out
}

/// The first site performing an effect outside `bound`, reported.
fn check_sites(ast: &mut Ast, rows: &Rows, sites: &[Site], bound: &HashSet<String>) -> bool {
    for s in sites {
        let mut bad = None;
        rows.site_effects(s, |e, shown| {
            if bad.is_none() && !bound.contains(e) {
                bad = Some(shown.to_string());
            }
        });
        if let Some(shown) = bad {
            let (line, end) = (ast.nodes[s.node].line, ast.nodes[s.node].end);
            let message = format!("unhandled effect {shown} in call to {}", s.what);
            report(ast, line, end, message);
            return true;
        }
    }
    false
}

/// Checks every bounded row; true if one is exceeded.
pub fn check_bounds(ast: &mut Ast, rows: &Rows) -> bool {
    let mut entry_bound: HashSet<String> = PLATFORM
        .iter()
        .filter(|e| rows.is_platform(ast, e))
        .map(|e| e.to_string())
        .collect();
    entry_bound.insert(FOREIGN.into());
    entry_bound.insert(THREAD.into());
    let workers = workers(ast, rows);
    let main = ast.main_function();
    let n = rows.sites.len();
    let mut bounds: Vec<Option<HashSet<String>>> = vec![None; n];
    for (f, bound) in bounds.iter_mut().enumerate() {
        let sf = &ast.functions[f];
        if sf.is_extern || sf.body.is_none() {
            continue;
        }
        let entry = Some(f) == main || workers.contains(&f) || sf.is_export;
        let written: Option<HashSet<String>> = if sf.has_effect_row || sf.is_pub {
            Some(
                sf.effects
                    .iter()
                    .map(|e| effect_qname(ast, &e.name, &e.ns))
                    .collect(),
            )
        } else {
            None
        };
        if entry && let Some(w) = &written {
            let mut extra: Vec<&String> = w.iter().filter(|e| !entry_bound.contains(*e)).collect();
            extra.sort();
            if let Some(e) = extra.first() {
                let (line, end) = (sf.name_at, sf.name_at);
                let message = format!(
                    "entry point {} leaves {e} unhandled, and only platform effects, Thread and Foreign reach an entry point",
                    sf.name
                );
                report(ast, line, end, message);
                return true;
            }
        }
        *bound = written.or_else(|| entry.then(|| entry_bound.clone()));
    }
    if check_sites(ast, rows, &rows.global_sites, &entry_bound) {
        return true;
    }
    for (f, bound) in bounds.iter().enumerate() {
        if let Some(b) = bound
            && check_sites(ast, rows, &rows.sites[f], b)
        {
            return true;
        }
    }
    let foreign: HashSet<String> = [FOREIGN.to_string()].into();
    for h in 0..ast.handlers.len() {
        let l = ast.handlers[h].line;
        if !ast.handlers[h].is_default || ast.prelude_file == Some(l.file_idx) {
            continue;
        }
        let mut w = Vec::new();
        for m in &ast.handlers[h].members {
            w.extend(rows.member_sites(ast, m));
        }
        if check_sites(ast, rows, &w, &foreign) {
            return true;
        }
    }
    false
}
