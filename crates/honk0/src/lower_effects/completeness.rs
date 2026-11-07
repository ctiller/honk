//! "A **handler** implements every member of a capability, either as a
//! named declaration or inline at a `with` expression" (effects §3.1): a
//! handler is for a capability, a `with` without members installs a
//! handler, and every member of the capability has a body.

use crate::ast::*;
use crate::diag::{Diagnostic, Line};

/// The members of the implicit `Check` (§3.3) and `Abort` capabilities.
const CHECK: [&str; 8] = [
    "index", "range", "capacity", "overflow", "divide", "convert", "stack", "contract",
];
const ABORT: [&str; 1] = ["abort"];

fn report(ast: &mut Ast, at: Line, msg: String) -> bool {
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
    true
}

/// The member names of the capability `name`, or None if it names none.
fn members(ast: &Ast, name: &str) -> Option<Vec<String>> {
    let implicit = match name {
        "Check" => Some(&CHECK[..]),
        "Abort" => Some(&ABORT[..]),
        _ => None,
    };
    if let Some(m) = implicit {
        return Some(m.iter().map(|s| s.to_string()).collect());
    }
    let (leaf, ns, _) = split_name(name, "");
    let e = *ast.find_ns(ns)?.effect_map.get(leaf)?;
    Some(
        ast.effects[e]
            .members
            .iter()
            .map(|m| m.name.clone())
            .collect(),
    )
}

fn missing(want: &[String], have: &[HandlerMember]) -> Option<String> {
    want.iter()
        .find(|m| !have.iter().any(|h| &h.name == *m))
        .cloned()
}

/// True if a handler is not for a capability, or leaves a member out.
pub fn check_completeness(ast: &mut Ast) -> bool {
    for h in 0..ast.handlers.len() {
        let hd = &ast.handlers[h];
        if hd.is_default || hd.broken {
            continue;
        }
        let (name, cap) = (hd.name.clone(), hd.effect_name.clone());
        let Some(want) = members(ast, &cap) else {
            let msg = format!("handler {name} is for {cap}, which names no capability");
            let at = ast.handlers[h].effect_at;
            return report(ast, at, msg);
        };
        if let Some(m) = missing(&want, &ast.handlers[h].members) {
            let msg = format!("handler {name} for {cap} does not implement {m}");
            let at = ast.handlers[h].name_at;
            return report(ast, at, msg);
        }
    }
    for n in 0..ast.nodes.len() {
        let NodeKind::WithExpr {
            handler_name,
            inline_members,
            is_inline,
            ..
        } = &ast.nodes[n].kind
        else {
            continue;
        };
        // At the handler's or capability's name.
        let at = ast
            .surface
            .with_name_at
            .get(&n)
            .copied()
            .unwrap_or(ast.nodes[n].line);
        let name = handler_name.clone();
        if !is_inline {
            if super::rows::named_handler(ast, &name).is_some() {
                continue;
            }
            let msg = if members(ast, &name).is_some() {
                format!(
                    "{name} names a capability, not a handler: a with installs a handler, \
                     or writes one inline with every member of {name} (§3.1)"
                )
            } else {
                format!("{name} names no handler")
            };
            return report(ast, at, msg);
        }
        let Some(want) = members(ast, &name) else {
            let msg = format!("{name} names no capability for an inline handler");
            return report(ast, at, msg);
        };
        if let Some(m) = missing(&want, inline_members) {
            let msg = format!("handler for {name} does not implement {m}");
            return report(ast, at, msg);
        }
    }
    false
}
