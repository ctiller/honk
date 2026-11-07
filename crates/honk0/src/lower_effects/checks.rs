use crate::ast::*;
use crate::clone::children;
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

/// A member declared `ensures false` never resumes (effects §3.1): a
/// handler's `resume` of it must prove `false`, which nothing can (proofs
/// §4.1).
pub fn check_resume_ensures_false(ast: &mut Ast) -> bool {
    // Each handler's members, inline or declared, with their capability.
    let mut sets: Vec<(String, String, Vec<HandlerMember>)> = Vec::new();
    for n in &ast.nodes {
        if let NodeKind::WithExpr {
            handler_name,
            inline_members,
            is_inline: true,
            ..
        } = &n.kind
        {
            sets.push((handler_name.clone(), String::new(), inline_members.clone()));
        }
    }
    for h in &ast.handlers {
        sets.push((h.effect_name.clone(), h.ns.clone(), h.members.clone()));
    }
    for (cap, ns, members) in sets {
        let (leaf, q_ns, _) = split_name(&cap, &ns);
        let Some(e) = ast
            .find_ns(q_ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            continue;
        };
        for m in members {
            let never = ast.effects[e].members.iter().any(|d| {
                d.name == m.name
                    && d.contracts.iter().any(|c| {
                        matches!(c.kind, ContractKind::Ensures)
                            && matches!(ast.nodes[c.expr].kind, NodeKind::BoolLit(false))
                    })
            });
            if !never {
                continue;
            }
            let mut work = vec![m.body];
            while let Some(n) = work.pop() {
                // (`resume v` is a return from the member's `#resume`.)
                if matches!(&ast.nodes[n].kind, NodeKind::Return { from, .. } if from == "#resume")
                {
                    let l = ast.nodes[n].line;
                    ast.report(Diagnostic::new(l.file_idx, l.line, l.col, "cannot prove false: the member ensures false, so it never resumes (proofs §4.1, effects §3.1)"));
                    return true;
                }
                children(ast, n, |c| work.push(c));
            }
        }
    }
    false
}

/// A result's `excl` right (language §9.7): a capability member's result
/// cannot be `excl`, and a function's must be derived from an `excl`
/// parameter, so one with none cannot declare it.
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
