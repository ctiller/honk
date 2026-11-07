use crate::ast::*;
use crate::diag::Diagnostic;

pub fn format_effect_name(ast: &Ast, name: &str, args: &[TypeId]) -> String {
    if args.is_empty() {
        name.to_string()
    } else {
        let mut s = format!("{name}<");
        for (i, &arg) in args.iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            crate::dump::dump_type(ast, arg, &mut s, usize::MAX);
        }
        s.push('>');
        s
    }
}

/// A result's `excl` right (language §9.7): a capability member's result
/// cannot be `excl`, and a function's must be derived from an `excl`
/// parameter, so one with none cannot declare it. A format overload's
/// parameters cannot be `excl` at all (§3.7).
pub fn check_excl_results(ast: &mut Ast) -> bool {
    let is_excl = |ast: &Ast, t: TypeId| {
        matches!(ast.types[t].kind, TypeKind::Ref { .. }) && ast.types[t].excl
    };
    let mut bad: Option<(crate::diag::Line, String)> = None;
    'eff: for e in &ast.effects {
        for m in &e.members {
            if m.rets.iter().any(|&r| is_excl(ast, r)) {
                bad = Some((
                    m.line,
                    format!(
                        "the result of capability member {} cannot be excl (§9.7)",
                        m.name
                    ),
                ));
                break 'eff;
            }
        }
    }
    // "An overload's parameters cannot be `excl` (§9.6)" (language §3.7).
    if bad.is_none() {
        bad = ast
            .functions
            .iter()
            .filter(|f| f.name == "format" && f.params.len() == 2 && !f.is_extern)
            .flat_map(|f| &f.params)
            .find(|p| p.ty.is_some_and(|t| is_excl(ast, t)))
            .map(|p| {
                let msg = format!(
                    "a format overload's parameter {} cannot be excl (§3.7, §9.6)",
                    p.name
                );
                (p.line, msg)
            });
    }
    if bad.is_none() {
        for f in &ast.functions {
            if f.body.is_none() || f.is_extern {
                continue;
            }
            if !f.rets.iter().any(|&r| is_excl(ast, r)) {
                continue;
            }
            if f.params
                .iter()
                .any(|p| p.ty.is_some_and(|t| is_excl(ast, t)))
            {
                continue;
            }
            bad = Some((
                f.name_at,
                format!(
                    "the excl result of {} must be derived from an excl parameter, and it has none (§9.7)",
                    f.name
                ),
            ));
            break;
        }
    }
    let Some((at, msg)) = bad else { return false };
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
    true
}
