//! Rename captured handler parameters while preserving lexical bindings.
use crate::ast::*;
use crate::clone::children;
use std::collections::{HashMap, HashSet};

type Renames = HashMap<String, String>;

pub(super) fn member(ast: &mut Ast, body: NodeId, params: &[Param], renames: &Renames) {
    let mut inner = renames.clone();
    for p in params {
        inner.remove(&p.name);
    }
    walk(ast, body, &inner);
}

fn arm(ast: &mut Ast, arm: MatchArm, renames: &Renames) {
    if let Some(e) = arm.expansion {
        walk(ast, e, renames);
    }
    let mut inner = renames.clone();
    if let Some(p) = arm.pat {
        for item in p.items {
            walk(ast, item.lo, renames);
            if let Some(hi) = item.hi {
                walk(ast, hi, renames);
            }
        }
        inner.remove(&p.binder);
    }
    if let Some(b) = arm.body {
        walk(ast, b, &inner);
    }
}

fn declaration_name(ast: &Ast, n: NodeId) -> Option<&str> {
    match ast.nodes[n].kind {
        NodeKind::FnDecl(f) => Some(&ast.functions[f].name),
        NodeKind::StructDecl(s) => Some(&ast.structs[s].name),
        NodeKind::EnumDecl(e) => Some(&ast.enums[e].name),
        NodeKind::AliasDecl(a) => Some(&ast.aliases[a].name),
        _ => None,
    }
}

fn walk(ast: &mut Ast, n: NodeId, renames: &Renames) {
    if renames.is_empty() {
        return;
    }
    match ast.nodes[n].kind.clone() {
        NodeKind::Ident { name, .. } if !name.contains("::") => {
            if let Some(to) = renames.get(&name) {
                ast.nodes[n].kind = NodeKind::Ident {
                    name: to.clone(),
                    ns: String::new(),
                };
            }
            return;
        }
        NodeKind::Block { stmts, tail, .. } => {
            let mut inner = renames.clone();
            let mut locals = HashSet::new();
            for &s in &stmts {
                if let NodeKind::VarDecl { names, .. } = &ast.nodes[s].kind {
                    locals.extend(names.iter().map(String::as_str));
                }
                if let Some(name) = declaration_name(ast, s)
                    && !locals.contains(name)
                {
                    inner.remove(name);
                }
            }
            for s in stmts {
                if let Some(name) = declaration_name(ast, s) {
                    inner.remove(name);
                }
                walk(ast, s, &inner);
                if let NodeKind::VarDecl { names, .. } = &ast.nodes[s].kind {
                    for name in names {
                        inner.remove(name);
                    }
                }
            }
            if let Some(t) = tail {
                walk(ast, t, &inner);
            }
            return;
        }
        NodeKind::FunVal { params, body, .. } => {
            member(ast, body, &params, renames);
            return;
        }
        NodeKind::FnDecl(f) => {
            let (_, f) = crate::clone::clone_fn(ast, f, ast.nodes[n].line);
            ast.nodes[n].kind = NodeKind::FnDecl(f);
            let sf = ast.functions[f].clone();
            let mut inner = renames.clone();
            inner.remove(&sf.name);
            for p in &sf.params {
                if let Some(d) = p.default_val {
                    walk(ast, d, &inner);
                }
                inner.remove(&p.name);
            }
            let mut contracts = sf.contracts;
            for c in &mut contracts {
                c.expr = crate::clone::clone_tree(ast, c.expr);
                walk(ast, c.expr, &inner);
            }
            ast.functions[f].contracts = contracts;
            if let Some(b) = sf.body {
                walk(ast, b, &inner);
            }
            if let Some(b) = sf.by_block {
                let b = crate::clone::clone_tree(ast, b);
                walk(ast, b, &inner);
                ast.functions[f].by_block = Some(b);
            }
            return;
        }
        NodeKind::ForLoop {
            var,
            idx_var,
            iter,
            body,
            ..
        } => {
            walk(ast, iter, renames);
            let mut inner = renames.clone();
            inner.remove(&var);
            inner.remove(&idx_var);
            walk(ast, body, &inner);
            return;
        }
        NodeKind::MatchExpr { scrutinee, arms } => {
            walk(ast, scrutinee, renames);
            for a in arms {
                arm(ast, a, renames);
            }
            return;
        }
        NodeKind::WithExpr {
            handler_args,
            inline_members,
            body,
            ..
        } => {
            for a in handler_args {
                walk(ast, a, renames);
            }
            for m in inline_members {
                member(ast, m.body, &m.params, renames);
            }
            walk(ast, body, renames);
            return;
        }
        NodeKind::ConstFor {
            names,
            constants,
            inits,
            arms,
            body,
            ..
        } => {
            for c in constants
                .into_iter()
                .chain(inits.into_iter().map(|i| i.val))
            {
                walk(ast, c, renames);
            }
            let mut inner = renames.clone();
            for name in names {
                inner.remove(&name);
            }
            for a in arms {
                arm(ast, a, &inner);
            }
            if let Some(b) = body {
                walk(ast, b, &inner);
            }
            return;
        }
        _ => {}
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        walk(ast, c, renames);
    }
}
