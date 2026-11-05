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
