//! Checked member postconditions belong to the Resume that produces the result.
use super::{Checks, binding, block, runtime_check_in};
use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::parser::capability::EXIT_RESUME;
use std::collections::HashMap;

/// Rename declaration parameters simultaneously, respecting local binders.
/// Ident.ns is ambient lookup context; qualified names include `::` in name.
fn substitute(ast: &mut Ast, id: NodeId, names: &HashMap<String, String>) {
    match ast.nodes[id].kind.clone() {
        NodeKind::Ident { name, .. } => {
            if let Some(to) = names.get(&name) {
                ast.nodes[id].kind = NodeKind::Ident {
                    name: to.clone(),
                    ns: String::new(),
                };
            }
            return;
        }
        NodeKind::FnDecl(f) => {
            let sf = ast.functions[f].clone();
            let mut active = names.clone();
            active.remove(&sf.name);
            for p in sf.params {
                active.remove(&p.name);
            }
            if let Some(body) = sf.body {
                substitute(ast, body, &active);
            }
            return;
        }
        NodeKind::FunVal { params, body, .. } => {
            let mut active = names.clone();
            for p in params {
                active.remove(&p.name);
            }
            substitute(ast, body, &active);
            return;
        }
        NodeKind::Block { stmts, tail, .. } => {
            let mut active = names.clone();
            for s in stmts {
                substitute(ast, s, &active);
                if let NodeKind::VarDecl { names, .. } = &ast.nodes[s].kind {
                    for name in names {
                        active.remove(name);
                    }
                }
            }
            if let Some(t) = tail {
                substitute(ast, t, &active);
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
            substitute(ast, iter, names);
            let mut active = names.clone();
            active.remove(&var);
            active.remove(&idx_var);
            substitute(ast, body, &active);
            return;
        }
        NodeKind::MatchExpr { scrutinee, arms } => {
            substitute(ast, scrutinee, names);
            for arm in arms {
                let mut active = names.clone();
                if let Some(p) = arm.pat {
                    active.remove(&p.binder);
                }
                if let Some(b) = arm.body {
                    substitute(ast, b, &active);
                }
            }
            return;
        }
        _ => {}
    }
    let mut kids = Vec::new();
    children(ast, id, |c| kids.push(c));
    for child in kids {
        substitute(ast, child, names);
    }
}

fn result_type(
    ast: &Ast,
    effect: EffectId,
    args: &[TypeId],
    t: TypeId,
    member_generics: &[GenericParam],
) -> Option<TypeId> {
    if mentions(ast, t, member_generics) {
        return None;
    }
    let generics = &ast.effects[effect].generics;
    if let TypeKind::Unresolved { name, .. } | TypeKind::Generic { name, .. } = &ast.types[t].kind
        && let Some(i) = generics.iter().position(|g| &g.name == name)
    {
        return args.get(i).copied();
    }
    fn mentions(ast: &Ast, t: TypeId, gs: &[GenericParam]) -> bool {
        match &ast.types[t].kind {
            TypeKind::Unresolved { name, args, .. } | TypeKind::Generic { name, args, .. } => {
                gs.iter().any(|g| &g.name == name) || args.iter().any(|&t| mentions(ast, t, gs))
            }
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
                mentions(ast, *sub, gs)
            }
            TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
                args.iter().any(|&t| mentions(ast, t, gs))
            }
            _ => false,
        }
    }
    (!mentions(ast, t, generics)).then_some(t)
}

struct Resume<'a> {
    decl: &'a EffectMember,
    params: &'a [Param],
    effect: EffectId,
    args: &'a [TypeId],
}

fn walk(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    id: NodeId,
    by: Option<NodeId>,
    ctx: &Resume<'_>,
) -> bool {
    match ast.nodes[id].kind.clone() {
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return false,
        NodeKind::ProofBy { expr, by_block } => {
            return walk(checks, ast, expr, Some(by_block), ctx);
        }
        NodeKind::WithExpr {
            handler_args, body, ..
        } => {
            let mut changed = false;
            for arg in handler_args {
                changed |= walk(checks, ast, arg, by, ctx);
            }
            return walk(checks, ast, body, by, ctx) || changed;
        }
        NodeKind::Return { vals, from, ns } if from == EXIT_RESUME => {
            let Some(by) = by.filter(|&b| runtime_check_in(ast, Some(b)).is_some()) else {
                return false;
            };
            let ensures: Vec<_> = ctx
                .decl
                .contracts
                .iter()
                .filter(|c| c.kind == ContractKind::Ensures)
                .cloned()
                .collect();
            if ensures.is_empty() {
                return false;
            }
            let line = ast.nodes[id].line;
            let rets: Option<Vec<_>> = ctx
                .decl
                .rets
                .iter()
                .map(|&t| result_type(ast, ctx.effect, ctx.args, t, &ctx.decl.generics))
                .collect();
            let Some(rets) = rets else {
                checks.errors.push((
                    by,
                    "runtime_check cannot instantiate this resume result type".into(),
                ));
                return false;
            };
            if vals.len() != rets.len() && !(vals.len() == 1 && rets.len() > 1) {
                checks.errors.push((
                    by,
                    "runtime_check needs the declared resume result shape".into(),
                ));
                return false;
            }
            let mut names: HashMap<_, _> = ctx
                .decl
                .params
                .iter()
                .filter(|p| !p.is_tracked)
                .zip(ctx.params.iter().filter(|p| !p.is_tracked))
                .map(|(d, p)| (d.name.clone(), p.name.clone()))
                .collect();
            let mut stmts = Vec::new();
            let mut values = Vec::new();
            let results: Vec<_> = (0..rets.len())
                .map(|i| format!("#resume_{id}_{i}"))
                .collect();
            if vals.len() == 1 && rets.len() > 1 {
                let decl = binding(ast, &results[0], vals[0], line);
                if let NodeKind::VarDecl { names, .. } = &mut ast.nodes[decl].kind {
                    *names = results.clone();
                }
                stmts.push(decl);
            } else {
                for (i, value) in vals.into_iter().enumerate() {
                    let decl = binding(ast, &results[i], value, line);
                    if let NodeKind::VarDecl { ty, .. } = &mut ast.nodes[decl].kind {
                        *ty = Some(rets[i]);
                    }
                    stmts.push(decl);
                }
            }
            if let Some(first) = results.first() {
                names.insert("result".into(), first.clone());
            }
            for name in results {
                values.push(ast.new_node(
                    NodeKind::Ident {
                        name,
                        ns: String::new(),
                    },
                    line,
                ));
            }
            for c in ensures {
                let expr = clone_tree(ast, c.expr);
                substitute(ast, expr, &names);
                stmts.push(ast.new_node(
                    NodeKind::AssertStmt {
                        expr,
                        by_block: Some(by),
                    },
                    line,
                ));
            }
            let resume = ast.new_node(
                NodeKind::Return {
                    vals: values,
                    from,
                    ns,
                },
                line,
            );
            stmts.push(resume);
            let replacement = block(ast, stmts, None, line);
            ast.nodes[id].kind = ast.nodes[replacement].kind.clone();
            return true;
        }
        _ => {}
    }
    let mut kids = Vec::new();
    children(ast, id, |c| kids.push(c));
    let mut changed = false;
    for child in kids {
        changed |= walk(checks, ast, child, by, ctx);
    }
    changed
}

fn member(
    checks: &mut Checks<'_>,
    ast: &mut Ast,
    effect: EffectId,
    args: &[TypeId],
    m: &HandlerMember,
) {
    let Some(decl) = ast.effects[effect]
        .members
        .iter()
        .find(|d| d.name == m.name)
        .cloned()
    else {
        return;
    };
    let ctx = Resume {
        decl: &decl,
        params: &m.params,
        effect,
        args,
    };
    if walk(checks, ast, m.body, None, &ctx) {
        // Named handler definitions are not children of function roots.
        // Each original identifier retains its ambient namespace; an empty
        // one must keep global lookup, not inherit the capability namespace.
        checks.walk(ast, m.body, "", None);
    }
}

pub(super) fn lower(checks: &mut Checks<'_>, ast: &mut Ast) {
    for h in ast.handlers.clone() {
        let q = crate::lower_effects::effect_qname(ast, &h.effect_name, &h.ns);
        if let Some(e) = ast.effects.iter().position(|e| e.qname == q) {
            for m in h.members {
                member(checks, ast, e, &h.effect_args, &m);
                // Named definitions are not children of the function roots.
                // Explicit local checks do not depend on having a postcondition.
                checks.walk(ast, m.body, "", None);
            }
        }
    }
    let count = ast.nodes.len();
    for id in 0..count {
        if let NodeKind::WithExpr {
            handler_name,
            inline_tyargs,
            inline_members,
            is_inline: true,
            ..
        } = ast.nodes[id].kind.clone()
        {
            let q = crate::lower_effects::effect_qname(ast, &handler_name, "");
            if let Some(e) = ast.effects.iter().position(|e| e.qname == q) {
                for m in inline_members {
                    member(checks, ast, e, &inline_tyargs, &m);
                }
            }
        }
    }
}
