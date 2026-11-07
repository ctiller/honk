//! Checks of the current surface made before effects are lowered: handler
//! member kinds and exits (effects §3.1), complete `Check` handlers (§3.3),
//! flat program parameters (language §11.3), atomics and constants
//! (§11.1), and the removed `str` builtin (§3.7).

use crate::ast::*;
use crate::clone::children;
use crate::diag::{Diagnostic, Line};

fn report(ast: &mut Ast, at: Line, msg: String) -> bool {
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
    true
}

fn shifted(l: Line, by: usize) -> Line {
    Line {
        col: l.col + by,
        ..l
    }
}

fn in_stdlib(ast: &Ast, l: Line) -> bool {
    ast.stdlib_file(l.file_idx)
        || ast
            .sources
            .get(l.file_idx)
            .is_some_and(|(p, _)| p.replace('\\', "/").contains("stdlib/"))
}

/// Runs every check; true if one failed.
pub fn check_surface(ast: &mut Ast) -> bool {
    if let Some((at, msg)) = ast.surface.deferred.first().cloned() {
        return report(ast, at, msg);
    }
    removed_str(ast)
        || member_kinds(ast)
        || check_handlers(ast)
        || program_params(ast)
        || member_shrinks(ast)
        || become_rules(ast)
        || constants(ast)
        || pool_members(ast)
        || member_param_growth(ast)
        || super::index_pools::check_index_pools(ast)
}

/// A capability member's parameter grants exactly the right written, write
/// when none is (language §9.7): its handlers grow it only when it is
/// declared `append` or `excl`.
fn member_param_growth(ast: &mut Ast) -> bool {
    for (cap, members) in handlers(ast) {
        let (leaf, ns, _) = split_name(&cap, "");
        let Some(e) = ast
            .find_ns(ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            continue;
        };
        for m in &members {
            let Some(d) = ast.effects[e].members.iter().find(|d| d.name == m.name) else {
                continue;
            };
            let write_only: Vec<String> = d
                .params
                .iter()
                .filter(|p| {
                    p.ty.is_some_and(|t| {
                        matches!(ast.types[t].kind, TypeKind::Ref { .. })
                            && !ast.types[t].excl
                            && !ast.surface.append_refs.contains(&t)
                    })
                })
                .map(|p| p.name.clone())
                .collect();
            // The handler's own name for each such parameter.
            let names: Vec<String> = d
                .params
                .iter()
                .zip(&m.params)
                .filter(|(dp, _)| write_only.contains(&dp.name))
                .map(|(_, hp)| hp.name.clone())
                .collect();
            if let Some((at, p)) = growth_of(ast, m.body, &names) {
                return report(ast, at, format!("growing {p} needs the append right"));
            }
        }
    }
    false
}

fn growth_of(ast: &Ast, n: NodeId, names: &[String]) -> Option<(Line, String)> {
    if let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name, .. } = &ast.nodes[*callee].kind
        && (matches!(name.as_str(), "push" | "append") || (name == "resize" && args.len() == 2))
        && let NodeKind::Ident { name: p, ns } = &ast.nodes[*obj].kind
        && ns.is_empty()
        && names.contains(p)
    {
        return Some((ast.nodes[*obj].line, p.clone()));
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter().find_map(|c| growth_of(ast, c, names))
}

/// A pool member (a `fn` member returning `T[>..]&`) returns a parameter
/// of its handler, or a direct field of a root struct the handler owns,
/// and a `let` field only as `const` (effects §3.7, language §3.4).
fn pool_members(ast: &mut Ast) -> bool {
    for h in ast.handlers.clone() {
        let (leaf, ns, _) = split_name(&h.effect_name, "");
        let Some(e) = ast
            .find_ns(ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            continue;
        };
        for m in &h.members {
            let Some(d) = ast.effects[e]
                .members
                .iter()
                .find(|d| d.name == m.name && !d.is_effect)
            else {
                continue;
            };
            let Some(&rt) = d.rets.first() else { continue };
            let TypeKind::Ref { sub, .. } = ast.types[rt].kind else {
                continue;
            };
            if !matches!(
                ast.types[sub].kind,
                TypeKind::Array {
                    akind: crate::token::ArrayKind::Grow,
                    ..
                }
            ) {
                continue;
            }
            let NodeKind::Block {
                stmts,
                tail: Some(t),
                ..
            } = &ast.nodes[m.body].kind
            else {
                continue;
            };
            if !stmts.is_empty() {
                continue;
            }
            let mut segs = Vec::new();
            let mut n = *t;
            while let NodeKind::Dot { obj, name, .. } = &ast.nodes[n].kind {
                segs.push(name.clone());
                n = *obj;
            }
            let NodeKind::Ident { name: root, ns } = &ast.nodes[n].kind else {
                continue;
            };
            let Some(p) = h.params.iter().find(|p| ns.is_empty() && &p.name == root) else {
                continue;
            };
            segs.reverse();
            if segs.is_empty() {
                continue;
            }
            let at = ast.nodes[n].line;
            let st = p.ty.and_then(|t| match ast.types[t].kind {
                TypeKind::Struct { st, .. } => Some(st),
                _ => None,
            });
            let Some(st) = st.filter(|&s| ast.structs[s].is_root) else {
                let msg = "a pool member must be a parameter or a component of a root struct the handler owns";
                return report(ast, at, msg.into());
            };
            let Some(f) = ast.structs[st]
                .fields
                .iter()
                .find(|f| f.name == segs[0])
                .cloned()
            else {
                let at = shifted(at, root.len() + 1);
                let msg = format!(
                    "root struct {} has no field {}",
                    ast.structs[st].name, segs[0]
                );
                return report(ast, at, msg);
            };
            if segs.len() > 1 {
                let msg = "a pool member must be a direct field of a root struct the handler owns";
                return report(ast, at, msg.into());
            }
            if f.is_const && !ast.types[rt].cq {
                let mut ts = String::new();
                if let Some(ft) = f.ty {
                    crate::dump::dump_type(ast, ft, &mut ts, usize::MAX);
                }
                let msg = format!(
                    "{root}.{} is a let component: its pool member returns const {ts}&",
                    f.name
                );
                return report(ast, at, msg);
            }
        }
    }
    false
}

const SHRINKS: [&str; 4] = ["pop", "pop_n", "clear", "resize"];

/// `p.pop()` and the like in `n`: the receiver of each shrinking call.
fn shrink_receivers(ast: &Ast, n: NodeId, out: &mut Vec<NodeId>) {
    if let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind
        && let NodeKind::Dot { obj, name, .. } = &ast.nodes[*callee].kind
        && SHRINKS.contains(&name.as_str())
        && (name != "resize" || args.len() == 1)
    {
        out.push(*obj);
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        shrink_receivers(ast, c, out);
    }
}

/// A handler member may shrink its handler's storage only when the member
/// is declared `excl` (effects §3.7), and a parameter borrowed without
/// `excl` not at all (language §9.6).
fn member_shrinks(ast: &mut Ast) -> bool {
    for h in ast.handlers.clone() {
        let (leaf, ns, _) = split_name(&h.effect_name, "");
        let Some(e) = ast
            .find_ns(ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            continue;
        };
        for m in &h.members {
            let mut recvs = Vec::new();
            shrink_receivers(ast, m.body, &mut recvs);
            for r in recvs {
                let NodeKind::Ident { name, ns } = &ast.nodes[r].kind else {
                    continue;
                };
                let Some(p) = h.params.iter().find(|p| ns.is_empty() && &p.name == name) else {
                    continue;
                };
                let borrowed = p.ty.is_some_and(|t| {
                    matches!(ast.types[t].kind, TypeKind::Ref { .. }) && !ast.types[t].excl
                });
                let declared = ast.effects[e]
                    .members
                    .iter()
                    .any(|d| d.name == m.name && d.excl.is_some());
                let at = ast.nodes[r].line;
                if borrowed {
                    return report(ast, at, format!("shrinking {name} needs the excl right"));
                }
                if !declared {
                    let msg = format!("{} shrinks {name} but is not declared excl", m.name);
                    return report(ast, at, msg);
                }
            }
        }
    }
    false
}

/// `become` (language §7.12): not inside a `with` region of its own
/// function, and passing nothing rooted in its frame.
fn become_rules(ast: &mut Ast) -> bool {
    for f in 0..ast.functions.len() {
        let Some(b) = ast.functions[f].body else {
            continue;
        };
        if let Some(r) = become_in_with(ast, b, false) {
            let name = ast.functions[f].name.clone();
            let at = ast.nodes[r].line;
            return report(
                ast,
                at,
                format!("become cannot appear inside a with region of {name}"),
            );
        }
        let ref_params: Vec<String> = ast.functions[f]
            .params
            .iter()
            .filter(|p| {
                p.ty.is_some_and(|t| {
                    matches!(
                        ast.types[t].kind,
                        TypeKind::Ref { .. } | TypeKind::Slice { .. }
                    )
                })
            })
            .map(|p| p.name.clone())
            .collect();
        if let Some((at, x)) = become_frame_arg(ast, b, &ref_params) {
            return report(
                ast,
                at,
                format!("become cannot pass {x}: it is rooted in this frame"),
            );
        }
    }
    false
}

fn is_become(ast: &Ast, n: NodeId) -> bool {
    matches!(&ast.nodes[n].kind, NodeKind::Return { from, .. } if from == "#become")
}

fn become_in_with(ast: &Ast, n: NodeId, inside: bool) -> Option<NodeId> {
    if inside && is_become(ast, n) {
        return Some(n);
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return None;
    }
    // A with's region, not its handler's members, is inside it.
    if let NodeKind::WithExpr {
        body, handler_args, ..
    } = &ast.nodes[n].kind
    {
        return handler_args
            .iter()
            .find_map(|&a| become_in_with(ast, a, inside))
            .or_else(|| become_in_with(ast, *body, true));
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| become_in_with(ast, c, inside))
}

/// A `become f(&x, ...)` argument borrowing a local or by-value parameter.
fn become_frame_arg(ast: &Ast, n: NodeId, ref_params: &[String]) -> Option<(Line, String)> {
    if is_become(ast, n)
        && let NodeKind::Return { vals, .. } = &ast.nodes[n].kind
        && let Some(&c) = vals.first()
        && let NodeKind::Call { args, .. } = &ast.nodes[c].kind
    {
        for &a in args {
            let inner = match &ast.nodes[a].kind {
                NodeKind::Unary {
                    op: crate::token::TType::BitAnd,
                    expr,
                } => Some(*expr),
                NodeKind::SliceExpr { obj, .. } => Some(*obj),
                _ => None,
            };
            if let Some(x) = inner
                && let NodeKind::Ident { name, ns } = &ast.nodes[x].kind
                && ns.is_empty()
                && !ref_params.contains(name)
            {
                return Some((ast.nodes[x].line, name.clone()));
            }
        }
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return None;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| become_frame_arg(ast, c, ref_params))
}

/// A constant global is never modified, and its initializer handles every
/// capability it uses other than `Check` and `Abort` (language §11.1).
fn constants(ast: &mut Ast) -> bool {
    const GROWS: [&str; 8] = [
        "push",
        "append",
        "pop",
        "pop_n",
        "clear",
        "resize",
        "alloc_index",
        "free",
    ];
    let mut consts = std::collections::HashSet::new();
    for &g in &ast.globals.clone() {
        if let NodeKind::VarDecl {
            is_var: false,
            names,
            inits,
            ..
        } = &ast.nodes[g].kind
        {
            consts.extend(names.iter().cloned());
            if let Some(&init) = inits.first()
                && let Some((at, f, e)) = effectful_call(ast, init, &[])
            {
                let msg = format!(
                    "the initializer of {} calls {f}, which uses {e}, and nothing inside the initializer handles it",
                    names[0]
                );
                return report(ast, at, msg);
            }
        }
    }
    // A local or parameter of the same name hides the constant.
    for n in &ast.nodes {
        if let NodeKind::VarDecl {
            is_global: false,
            names,
            ..
        } = &n.kind
        {
            for x in names {
                consts.remove(x);
            }
        }
    }
    for f in &ast.functions {
        for p in &f.params {
            consts.remove(&p.name);
        }
    }
    for n in 0..ast.nodes.len() {
        let NodeKind::Call { callee, .. } = &ast.nodes[n].kind else {
            continue;
        };
        let NodeKind::Dot { obj, name, .. } = &ast.nodes[*callee].kind else {
            continue;
        };
        if !GROWS.contains(&name.as_str()) || in_stdlib(ast, ast.nodes[n].line) {
            continue;
        }
        if let NodeKind::Ident { name: x, ns } = &ast.nodes[*obj].kind
            && ns.is_empty()
            && consts.contains(x)
            && !ast.surface.atomics.contains(x)
        {
            let at = ast.nodes[*obj].line;
            return report(ast, at, format!("the constant {x} is never modified"));
        }
    }
    false
}

/// A call in `n` of a function whose written row is not empty.
/// The first call in an initializer of a function whose written row uses a
/// capability, other than `Check` or `Abort`, that no `with` inside the
/// initializer handles (language §11.1): its line, the function, and the
/// capability.
fn effectful_call(ast: &Ast, n: NodeId, handled: &[String]) -> Option<(Line, String, String)> {
    if let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
        && let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind
    {
        let (leaf, q_ns, _) = split_name(name, ns);
        let unhandled = |f: FnId| {
            let sf = &ast.functions[f];
            if !sf.has_effect_row {
                return None;
            }
            sf.effects.iter().find_map(|e| {
                let q = super::effect_qname(ast, &e.name, &e.ns);
                (!matches!(e.name.as_str(), "Check" | "Abort") && !handled.contains(&q))
                    .then(|| e.name.clone())
            })
        };
        if let Some(fs) = ast.find_ns(q_ns).and_then(|t| t.function_map.get(leaf))
            && !fs.is_empty()
            && fs.iter().all(|&f| unhandled(f).is_some())
            && let Some(e) = unhandled(fs[0])
        {
            return Some((ast.nodes[n].line, leaf.to_string(), e));
        }
    }
    let mut inner;
    let handled = match super::rows::with_effect(ast, n) {
        Some(e) => {
            inner = handled.to_vec();
            inner.push(e);
            &inner[..]
        }
        None => handled,
    };
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| effectful_call(ast, c, handled))
}

/// `str(...)` is gone: an interpolated literal builds text (§3.7).
fn removed_str(ast: &mut Ast) -> bool {
    if ast
        .find_ns("")
        .is_some_and(|t| t.function_map.contains_key("str"))
    {
        return false;
    }
    for n in 0..ast.nodes.len() {
        if let NodeKind::Call { callee, .. } = &ast.nodes[n].kind
            && matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, ns } if name == "str" && ns.is_empty())
            && !ast.surface.fliterals.contains(&n)
            && !in_stdlib(ast, ast.nodes[n].line)
        {
            let l = ast.nodes[n].line;
            return report(ast, l, "unknown function: str".into());
        }
    }
    false
}

/// Every handler (named, inline, or a capability's defaults) of a
/// capability: its members, with the capability's name.
fn handlers(ast: &Ast) -> Vec<(String, Vec<HandlerMember>)> {
    let mut out: Vec<(String, Vec<HandlerMember>)> = ast
        .handlers
        .iter()
        .map(|h| (h.effect_name.clone(), h.members.clone()))
        .collect();
    for n in &ast.nodes {
        if let NodeKind::WithExpr {
            handler_name,
            inline_members,
            is_inline: true,
            ..
        } = &n.kind
        {
            out.push((handler_name.clone(), inline_members.clone()));
        }
    }
    out
}

/// A handler member is declared with its member's kind, a `fn` member's
/// body neither unwinds nor returns from an outer function, and every path
/// of an `effect` member's body ends in an exit (§3.1).
fn member_kinds(ast: &mut Ast) -> bool {
    for (cap, members) in handlers(ast) {
        let (leaf, ns, _) = split_name(&cap, "");
        let Some(e) = ast
            .find_ns(ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            continue;
        };
        for m in &members {
            let Some(d) = ast.effects[e].members.iter().find(|d| d.name == m.name) else {
                continue;
            };
            let name_at = shifted(m.line, if m.is_effect { 7 } else { 3 });
            if d.is_effect != m.is_effect {
                let kind = if d.is_effect { "effect" } else { "fn" };
                let msg = format!(
                    "{leaf}::{} is a{} {kind} member, so its handler declares it with {kind}",
                    m.name,
                    if d.is_effect { "n" } else { "" }
                );
                return report(ast, name_at, msg);
            }
            if !m.is_effect
                && let Some((at, f)) = return_from(ast, m.body)
            {
                let msg = format!(
                    "{leaf}::{} is a fn member, so its handler returns to the caller and cannot return from {f}",
                    m.name
                );
                return report(ast, at, msg);
            }
            if m.is_effect && !ends_in_exit(ast, m.body) {
                let msg = format!(
                    "this path of {} ends without resume, unwind, become or return … from",
                    m.name
                );
                return report(ast, name_at, msg);
            }
        }
    }
    false
}

/// A `return … from f` in `n` (not in nested functions).
fn return_from(ast: &Ast, n: NodeId) -> Option<(Line, String)> {
    if let NodeKind::Return { from, .. } = &ast.nodes[n].kind
        && !from.is_empty()
        && !from.starts_with('#')
    {
        return Some((ast.nodes[n].line, from.clone()));
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return None;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter().find_map(|c| return_from(ast, c))
}

/// Whether every path of `n` ends in an exit, a loop, or a call that ends
/// execution (`exit`, `abort`).
fn ends_in_exit(ast: &Ast, n: NodeId) -> bool {
    match &ast.nodes[n].kind {
        NodeKind::Return { .. } | NodeKind::LoopExpr { .. } => true,
        NodeKind::Block { stmts, tail, .. } => {
            tail.map(|t| ends_in_exit(ast, t)).unwrap_or(false)
                || stmts.iter().any(|&s| ends_in_exit(ast, s))
        }
        NodeKind::IfExpr {
            then_b,
            else_b: Some(e),
            ..
        } => ends_in_exit(ast, *then_b) && ends_in_exit(ast, *e),
        NodeKind::MatchExpr { arms, .. } => arms
            .iter()
            .all(|a| a.body.is_some_and(|b| ends_in_exit(ast, b))),
        NodeKind::Call { callee, .. } => matches!(&ast.nodes[*callee].kind,
            NodeKind::Ident { name, .. } if matches!(split_name(name, "").0, "exit" | "abort" | "native_stack_overflow_abort")),
        _ => false,
    }
}

/// A `with Check { ... }` implements every member (§3.3).
fn check_handlers(ast: &mut Ast) -> bool {
    const MEMBERS: [&str; 8] = [
        "index", "range", "capacity", "overflow", "divide", "convert", "stack", "contract",
    ];
    for n in 0..ast.nodes.len() {
        if let NodeKind::WithExpr {
            handler_name,
            inline_members,
            is_inline: true,
            ..
        } = &ast.nodes[n].kind
            && handler_name == "Check"
            && let Some(m) = MEMBERS
                .iter()
                .find(|m| !inline_members.iter().any(|h| h.name == **m))
        {
            let at = shifted(ast.nodes[n].line, 5);
            let msg = format!("handler for Check does not implement {m}");
            return report(ast, at, msg);
        }
    }
    false
}

/// A program's parameters are flat (language §11.3): no references or
/// slices, since `build` copies them.
fn program_params(ast: &mut Ast) -> bool {
    let mut progs: Vec<FnId> = ast.surface.programs.keys().copied().collect();
    progs.sort();
    for f in progs {
        let sf = &ast.functions[f];
        if sf.name == "main" {
            continue;
        }
        for p in &sf.params {
            let Some(t) = p.ty else { continue };
            if matches!(
                ast.types[t].kind,
                TypeKind::Ref { .. } | TypeKind::Slice { .. }
            ) {
                let msg = format!("parameter {} of program {} is not flat", p.name, sf.name);
                let at = p.line;
                return report(ast, at, msg);
            }
        }
    }
    false
}
