use std::collections::HashSet;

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

pub fn check_continuation_multi_shot(ast: &mut Ast) -> bool {
    let mut reported = false;
    for nid in 0..ast.nodes.len() {
        let inline_members = match &ast.nodes[nid].kind {
            NodeKind::WithExpr { inline_members, .. } => inline_members.clone(),
            _ => continue,
        };
        for m in &inline_members {
            if let Some(k_param) = m.params.iter().find(|p| p.is_tracked || p.name == "k") {
                let k_name = k_param.name.clone();
                let mut resume_calls = Vec::new();
                let mut to_visit = vec![m.body];
                while let Some(curr) = to_visit.pop() {
                    if let NodeKind::Call {
                        callee, ref args, ..
                    } = ast.nodes[curr].kind
                        && let NodeKind::Ident { ref name, .. } = ast.nodes[callee].kind
                        && name == "resume"
                        && !args.is_empty()
                        && let NodeKind::Ident { ref name, .. } = ast.nodes[args[0]].kind
                        && name == &k_name
                    {
                        resume_calls.push(curr);
                    }
                    children(ast, curr, |c| to_visit.push(c));
                }
                if resume_calls.len() > 1 {
                    resume_calls.sort_by_key(|&c| (ast.nodes[c].line.line, ast.nodes[c].line.col));
                    let second = resume_calls[1];
                    let line = ast.nodes[second].line;
                    let end = ast.nodes[second].end;
                    ast.report(Diagnostic {
                        file_idx: line.file_idx,
                        line: line.line,
                        col: line.col,
                        end_line: end.line,
                        end_col: end.col,
                        message: format!(
                            "tracked continuation {} cannot be consumed more than once",
                            k_name
                        ),
                        ..Default::default()
                    });
                    reported = true;
                }
            }
        }
    }
    reported
}

fn walk_check_unhandled(
    ast: &mut Ast,
    nid: NodeId,
    stack: &mut Vec<HashSet<String>>,
    reported: &mut bool,
) {
    if *reported {
        return;
    }
    let mut pushed = false;
    if let NodeKind::WithExpr {
        ref handler_name,
        ref inline_tyargs,
        ..
    } = ast.nodes[nid].kind
    {
        let mut new_set = stack.last().unwrap().clone();
        new_set.insert(handler_name.clone());
        if !inline_tyargs.is_empty() {
            new_set.insert(format_effect_name(ast, handler_name, inline_tyargs));
        }
        if let Some(hid) = ast.handlers.iter().position(|h| h.name == *handler_name) {
            let h = &ast.handlers[hid];
            new_set.insert(h.effect_name.clone());
            if !h.effect_args.is_empty() {
                new_set.insert(format_effect_name(ast, &h.effect_name, &h.effect_args));
            }
        }
        stack.push(new_set);
        pushed = true;
    }

    if let NodeKind::Call { callee, .. } = ast.nodes[nid].kind
        && let NodeKind::Ident { ref name, ref ns } = ast.nodes[callee].kind
    {
        let current_allowed = stack.last().unwrap();
        if ns.is_empty()
            && let Some(callee_fid) = ast.functions.iter().position(|f| f.name == *name)
        {
            let callee_sf = &ast.functions[callee_fid];
            for eff in &callee_sf.effects {
                let eff_str = format_effect_name(ast, &eff.name, &eff.args);
                if !current_allowed.contains(&eff_str) && !current_allowed.contains(&eff.name) {
                    let line = ast.nodes[nid].line;
                    let end = ast.nodes[nid].end;
                    ast.report(Diagnostic {
                        file_idx: line.file_idx,
                        line: line.line,
                        col: line.col,
                        end_line: end.line,
                        end_col: end.col,
                        message: format!("unhandled effect {} in call to {}", eff_str, name),
                        ..Default::default()
                    });
                    *reported = true;
                    if pushed {
                        stack.pop();
                    }
                    return;
                }
            }
        }
    }

    let mut kids = Vec::new();
    children(ast, nid, |c| kids.push(c));
    for c in kids {
        walk_check_unhandled(ast, c, stack, reported);
        if *reported {
            break;
        }
    }
    if pushed {
        stack.pop();
    }
}

pub fn check_unhandled_effects(ast: &mut Ast) -> bool {
    let mut reported = false;
    for sf_idx in 0..ast.functions.len() {
        let mut allowed: HashSet<String> = ast.functions[sf_idx]
            .effects
            .iter()
            .map(|e| format_effect_name(ast, &e.name, &e.args))
            .collect();
        for e in &ast.functions[sf_idx].effects {
            allowed.insert(e.name.clone());
        }
        if let Some(body) = ast.functions[sf_idx].body {
            let mut stack = vec![allowed];
            walk_check_unhandled(ast, body, &mut stack, &mut reported);
            if reported {
                break;
            }
        }
    }
    reported
}
