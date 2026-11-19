//! Freezing (language §9.6): while an `excl` borrow is live, its target,
//! and its ancestors and anything inside it, may not be named except
//! through that borrow. honk0 checks it within a block, syntactically: a
//! holder bound to an `excl` lend (`let r = if c { excl a } else { excl b }`,
//! `d.r .= excl d.own`, `let r = pick(excl a, excl b)` for a result declared
//! `excl`) is live until the last statement of the block naming it, and a
//! struct literal's later fields may not name what an earlier one lent.

use crate::ast::*;
use crate::clone::children;
use crate::diag::{Diagnostic, Line};

/// An expression's storage path (`d.own`, `tops[..]` as `tops`), if it is one.
fn path(ast: &Ast, n: NodeId) -> Option<Vec<String>> {
    match &ast.nodes[n].kind {
        NodeKind::Ident { name, ns } if ns.is_empty() => Some(vec![name.clone()]),
        NodeKind::Dot { obj, name, .. } => {
            let mut p = path(ast, *obj)?;
            p.push(name.clone());
            Some(p)
        }
        NodeKind::Index { obj, .. } | NodeKind::SliceExpr { obj, .. } => path(ast, *obj),
        NodeKind::Unary {
            op: crate::token::TType::BitAnd,
            expr,
        } => path(ast, *expr),
        _ => None,
    }
}

/// Where a path expression starts: its root name.
fn start(ast: &Ast, n: NodeId) -> Line {
    match &ast.nodes[n].kind {
        NodeKind::Dot { obj, .. }
        | NodeKind::Index { obj, .. }
        | NodeKind::SliceExpr { obj, .. }
        | NodeKind::Unary { expr: obj, .. } => start(ast, *obj),
        _ => ast.nodes[n].line,
    }
}

fn overlap(a: &[String], b: &[String]) -> bool {
    let n = a.len().min(b.len());
    a[..n] == b[..n]
}

fn show(p: &[String]) -> String {
    p.join(".")
}

/// The paths lent `excl` in `n` (not inside nested functions).
fn lends(ast: &Ast, n: NodeId, out: &mut Vec<Vec<String>>) {
    if ast.nodes[n].excl_at.is_some()
        && let Some(p) = path(ast, n)
    {
        out.push(p);
        return;
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        lends(ast, c, out);
    }
}

/// The first expression in `n` naming a path that overlaps one of
/// `frozen` but is not inside the holder `holder`.
fn first_use(
    ast: &Ast,
    n: NodeId,
    frozen: &[Vec<String>],
    holder: &[String],
) -> Option<(NodeId, usize)> {
    if let Some(p) = path(ast, n)
        && !matches!(ast.nodes[n].kind, NodeKind::Unary { .. })
    {
        let through_holder = !holder.is_empty() && overlap(&p, holder) && p.len() >= holder.len();
        if !through_holder
            && ast.nodes[n].excl_at.is_none()
            && let Some(i) = frozen.iter().position(|f| overlap(f, &p))
        {
            return Some((n, i));
        }
        // The path's own prefix is not a use of its own; its index
        // expressions are.
        return index_exprs(ast, n)
            .into_iter()
            .find_map(|c| first_use(ast, c, frozen, holder));
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter()
        .find_map(|c| first_use(ast, c, frozen, holder))
}

/// The index and bound expressions along a path.
fn index_exprs(ast: &Ast, n: NodeId) -> Vec<NodeId> {
    match &ast.nodes[n].kind {
        NodeKind::Dot { obj, .. } | NodeKind::Unary { expr: obj, .. } => index_exprs(ast, *obj),
        NodeKind::Index { obj, idx } => {
            let mut v = index_exprs(ast, *obj);
            v.push(*idx);
            v
        }
        NodeKind::SliceExpr { obj, lo, hi, .. } => {
            let mut v = index_exprs(ast, *obj);
            v.extend(lo.iter().chain(hi.iter()).copied());
            v
        }
        _ => Vec::new(),
    }
}

/// The lends a holder bound to `init` keeps: an `excl` lend itself, those
/// of a branch's result, a literal's fields, or a call whose result is
/// declared `excl`.
fn held(ast: &Ast, init: NodeId, out: &mut Vec<Vec<String>>) {
    if ast.nodes[init].excl_at.is_some() {
        if let Some(p) = path(ast, init) {
            out.push(p);
        }
        return;
    }
    match &ast.nodes[init].kind {
        NodeKind::IfExpr { then_b, else_b, .. } => {
            held(ast, *then_b, out);
            if let Some(e) = else_b {
                held(ast, *e, out);
            }
        }
        NodeKind::Block { tail: Some(t), .. } => held(ast, *t, out),
        NodeKind::StructLit { .. } => lends(ast, init, out),
        NodeKind::Call { args, .. } if excl_result(ast, init) => {
            // Only the arguments the result may be rooted in (§9.7
            // Returns): those whose pointee may be or reach the result's.
            for (i, &a) in args.iter().enumerate() {
                if result_may_root_in(ast, init, i) {
                    lends(ast, a, out);
                }
            }
        }
        _ => {}
    }
}

/// Whether `n` rebinds the holder (`r .= ...`), nested functions included.
fn rebinds(ast: &Ast, n: NodeId, holder: &[String]) -> bool {
    if let NodeKind::Assign {
        op: crate::token::TType::DotAssign,
        lhs,
        ..
    } = &ast.nodes[n].kind
        && path(ast, *lhs).as_deref() == Some(holder)
    {
        return true;
    }
    if let NodeKind::FnDecl(f) = ast.nodes[n].kind {
        return ast.functions[f]
            .body
            .is_some_and(|b| rebinds(ast, b, holder));
    }
    let mut found = false;
    children(ast, n, |c| found |= rebinds(ast, c, holder));
    found
}

fn mentions(ast: &Ast, n: NodeId, holder: &[String]) -> bool {
    if path(ast, n).is_some_and(|p| overlap(&p, holder) && p.len() >= holder.len()) {
        return true;
    }
    let mut found = false;
    children(ast, n, |c| found |= mentions(ast, c, holder));
    found
}

/// The first whole assignment in `n` (not in nested functions) to one of
/// `paths`.
fn whole_assign(ast: &Ast, n: NodeId, paths: &[Vec<String>]) -> Option<(Line, Vec<String>)> {
    if let NodeKind::Assign {
        op: crate::token::TType::Assign,
        lhs,
        ..
    } = &ast.nodes[n].kind
        // (An element's assignment is not the array's.)
        && !matches!(ast.nodes[*lhs].kind, NodeKind::Index { .. })
        && let Some(p) = path(ast, *lhs)
        && paths.contains(&p)
    {
        return Some((start(ast, *lhs), p));
    }
    if matches!(
        ast.nodes[n].kind,
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
    ) {
        return None;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    kids.into_iter().find_map(|c| whole_assign(ast, c, paths))
}

fn pos(l: Line) -> (usize, usize) {
    (l.line, l.col)
}

/// Where the borrow a statement's last mention of `holder` keeps ends: the
/// end of the innermost call or assignment around that mention, which
/// holds it until it completes.
fn last_mention(ast: &Ast, n: NodeId, holder: &[String]) -> (usize, usize) {
    fn walk(ast: &Ast, n: NodeId, holder: &[String], within: (usize, usize)) -> (usize, usize) {
        let within = match ast.nodes[n].kind {
            NodeKind::Call { .. } | NodeKind::Assign { .. } => pos(ast.nodes[n].end),
            _ => within,
        };
        let mut best = (0, 0);
        if path(ast, n).is_some_and(|p| overlap(&p, holder) && p.len() >= holder.len()) {
            best = within;
        }
        children(ast, n, |c| best = best.max(walk(ast, c, holder, within)));
        best
    }
    walk(ast, n, holder, (usize::MAX, usize::MAX))
}

/// Whether call `c` names a function whose result is declared `excl`.
fn excl_result(ast: &Ast, c: NodeId) -> bool {
    let NodeKind::Call { callee, .. } = &ast.nodes[c].kind else {
        return false;
    };
    let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind else {
        return false;
    };
    let (leaf, q_ns, _) = split_name(name, ns);
    ast.find_ns(q_ns)
        .and_then(|t| t.function_map.get(leaf))
        .is_some_and(|fs| {
            fs.iter().any(|&f| {
                ast.functions[f]
                    .rets
                    .first()
                    .is_some_and(|&t| ast.types[t].excl)
            })
        })
}

/// Whether the `excl` result of call `c` may be rooted in its argument `i`
/// (§9.2): the argument's pointee may be the result's pointee, or hold or
/// reach one, under some overload with an `excl` result.
fn result_may_root_in(ast: &Ast, c: NodeId, i: usize) -> bool {
    let NodeKind::Call { callee, .. } = &ast.nodes[c].kind else {
        return true;
    };
    let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind else {
        return true;
    };
    let (leaf, q_ns, _) = split_name(name, ns);
    let Some(fs) = ast.find_ns(q_ns).and_then(|t| t.function_map.get(leaf)) else {
        return true;
    };
    fs.iter().any(|&f| {
        let func = &ast.functions[f];
        let Some(&rt) = func.rets.first() else {
            return false;
        };
        if !ast.types[rt].excl {
            return false;
        }
        let pointee = |t: TypeId| match ast.types[t].kind {
            TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } => Some(sub),
            _ => None,
        };
        let Some(pt) = func.params.get(i).and_then(|p| p.ty) else {
            return true;
        };
        match (pointee(rt), pointee(pt)) {
            (Some(r), Some(p)) => may_reach(ast, p, r, &mut Vec::new()),
            (_, None) => false,
            _ => true,
        }
    })
}

/// Whether storage of type `from` may be, hold, or reach (through
/// references, slices and elements) storage of type `to`; true where a
/// type is not known yet.
fn may_reach(ast: &Ast, from: TypeId, to: TypeId, seen: &mut Vec<String>) -> bool {
    if may_be(ast, from, to) {
        return true;
    }
    match &ast.types[from].kind {
        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool | TypeKind::Void => {
            false
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            may_reach(ast, *sub, to, seen)
        }
        TypeKind::Struct { st, args, .. } if args.is_empty() => {
            let sd = &ast.structs[*st];
            if seen.contains(&sd.qname) {
                return false;
            }
            seen.push(sd.qname.clone());
            sd.fields
                .iter()
                .any(|f| f.ty.is_none_or(|ft| may_reach(ast, ft, to, seen)))
        }
        TypeKind::Unresolved { name, ns, args, .. } if args.is_empty() => {
            let Some(&st) = ast.find_ns(ns).and_then(|t| t.struct_map.get(name)) else {
                return true;
            };
            let sd = &ast.structs[st];
            if !sd.generics.is_empty() {
                return true;
            }
            if seen.contains(&sd.qname) {
                return false;
            }
            seen.push(sd.qname.clone());
            sd.fields
                .iter()
                .any(|f| f.ty.is_none_or(|ft| may_reach(ast, ft, to, seen)))
        }
        _ => true,
    }
}

/// Whether types `a` and `b` may be the same type; true where either is not
/// known yet.
fn may_be(ast: &Ast, a: TypeId, b: TypeId) -> bool {
    use TypeKind::*;
    match (&ast.types[a].kind, &ast.types[b].kind) {
        (PrimInt(x), PrimInt(y)) => x == y,
        (PrimFloat { is_f32: x }, PrimFloat { is_f32: y }) => x == y,
        (PrimBool, PrimBool) | (Void, Void) => true,
        (
            Array {
                akind: ka, sub: sa, ..
            },
            Array {
                akind: kb, sub: sb, ..
            },
        ) => ka == kb && may_be(ast, *sa, *sb),
        (Slice { sub: sa }, Slice { sub: sb }) | (Ref { sub: sa, .. }, Ref { sub: sb, .. }) => {
            may_be(ast, *sa, *sb)
        }
        (Struct { st: x, .. }, Struct { st: y, .. }) => x == y,
        (Enum { en: x, .. }, Enum { en: y, .. }) => x == y,
        (Unresolved { name: x, .. }, Unresolved { name: y, .. }) => x == y,
        (Unresolved { .. } | Generic { .. } | Variant { .. }, _)
        | (_, Unresolved { .. } | Generic { .. } | Variant { .. }) => true,
        _ => false,
    }
}

/// A statement binding a holder to `excl` lends: the holder and the lends.
fn binding(ast: &Ast, s: NodeId) -> Option<(Vec<String>, Vec<Vec<String>>)> {
    let (holder, init) = match &ast.nodes[s].kind {
        NodeKind::VarDecl { names, inits, .. } if names.len() == 1 && inits.len() == 1 => {
            (vec![names[0].clone()], inits[0])
        }
        NodeKind::Assign {
            op: crate::token::TType::DotAssign,
            lhs,
            rhs,
        } => (path(ast, *lhs)?, *rhs),
        _ => return None,
    };
    let mut out = Vec::new();
    held(ast, init, &mut out);
    (!out.is_empty()).then_some((holder, out))
}

fn report(ast: &mut Ast, at: Line, what: &[String], holder: &str) {
    let msg = format!(
        "cannot use {}: it is lent exclusively to {holder} (§9.6)",
        show(what)
    );
    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
}

/// Checks the statements after `all[i]`, which binds `holder` to the
/// `frozen` lends, until the holder's borrow ends; a statement moving the
/// holder whole into a new binding (`let moved = t;`) transfers the borrow
/// (§9.6). True if one is wrong.
fn check_holder(
    ast: &mut Ast,
    all: &[NodeId],
    mut i: usize,
    mut holder: Vec<String>,
    frozen: &[Vec<String>],
) -> bool {
    loop {
        let Some(mut last) = (i + 1..all.len())
            .rev()
            .find(|&k| mentions(ast, all[k], &holder))
        else {
            return false;
        };
        // A rebinding ends the borrow.
        if let Some(k) = (i + 1..=last).find(|&k| rebinds(ast, all[k], &holder)) {
            last = k;
        }
        let end = last_mention(ast, all[last], &holder);
        for &k in &all[i + 1..=last] {
            if let Some((at, f)) = first_use(ast, k, frozen, &holder)
                // In the holder's last statement, the borrow ends
                // where the holder is last named.
                && (k != all[last] || pos(start(ast, at)) < end)
            {
                let (l, w) = (start(ast, at), frozen[f].clone());
                // The shorter of the named and the lent path.
                let what = path(ast, at).filter(|p| p.len() < w.len()).unwrap_or(w);
                report(ast, l, &what, &show(&holder));
                return true;
            }
        }
        let Some(next) = moved_into(ast, all[last], &holder) else {
            return false;
        };
        i = last;
        holder = next;
    }
}

/// The new holder when statement `s` moves `holder` whole into a binding.
fn moved_into(ast: &Ast, s: NodeId, holder: &[String]) -> Option<Vec<String>> {
    let NodeKind::VarDecl { names, inits, .. } = &ast.nodes[s].kind else {
        return None;
    };
    (names.len() == 1 && inits.len() == 1 && path(ast, inits[0]).as_deref() == Some(holder))
        .then(|| vec![names[0].clone()])
}

/// Checks every block and struct literal; true if one is wrong.
pub fn check_freezing(ast: &mut Ast) -> bool {
    for n in 0..ast.nodes.len() {
        match &ast.nodes[n].kind {
            NodeKind::Block { stmts, tail, .. } => {
                let mut all = stmts.clone();
                all.extend(*tail);
                for i in 0..all.len() {
                    if let Some((holder, frozen)) = binding(ast, all[i])
                        && check_holder(ast, &all, i, holder, &frozen)
                    {
                        return true;
                    }
                }
            }
            NodeKind::WithExpr {
                handler_name,
                handler_args,
                body,
                ..
            } => {
                // A handler's `excl` parameter freezes its lender for the
                // region (effects §3.7).
                let (name, args, body) = (handler_name.clone(), handler_args.clone(), *body);
                // A whole assignment is an excl use (§9.6) of what the handler
                // borrows for the region.
                let params: Vec<Option<TypeId>> = super::named_handler(ast, &name)
                    .map(|h| ast.handlers[h].params.iter().map(|p| p.ty).collect())
                    .unwrap_or_default();
                let resizable = |i: usize| {
                    params.get(i).copied().flatten().is_some_and(|t| {
                        matches!(ast.types[t].kind, TypeKind::Ref { sub, .. }
                        if matches!(ast.types[sub].kind, TypeKind::Array {
                            akind: crate::token::ArrayKind::Grow
                                | crate::token::ArrayKind::GrowShrink,
                            ..
                        }))
                    })
                };
                let borrowed: Vec<Vec<String>> = args
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| resizable(i))
                    .map(|(_, a)| a)
                    .filter(|&&a| {
                        ast.nodes[a].excl_at.is_none()
                            && matches!(
                                ast.nodes[a].kind,
                                NodeKind::Unary {
                                    op: crate::token::TType::BitAnd,
                                    ..
                                }
                            )
                    })
                    .filter_map(|&a| path(ast, a))
                    .collect();
                if let Some((at, p)) = whole_assign(ast, body, &borrowed) {
                    let shown = split_name(&name, "").0.to_string();
                    let msg = format!(
                        "cannot assign {} while {shown}'s borrow of it is live (for the with region) (§9.6)",
                        show(&p)
                    );
                    ast.report(Diagnostic::new(at.file_idx, at.line, at.col, msg));
                    return true;
                }
                let mut frozen = Vec::new();
                for &a in &args {
                    lends(ast, a, &mut frozen);
                }
                if let Some((at, f)) = first_use(ast, body, &frozen, &[]) {
                    let w = frozen[f].clone();
                    let what = path(ast, at).filter(|p| p.len() < w.len()).unwrap_or(w);
                    let l = start(ast, at);
                    report(ast, l, &what, split_name(&name, "").0);
                    return true;
                }
            }
            NodeKind::StructLit { inits, .. } => {
                let inits = inits.clone();
                let mut lent: Vec<(Vec<String>, String)> = Vec::new();
                for fi in &inits {
                    let frozen: Vec<Vec<String>> = lent.iter().map(|e| e.0.clone()).collect();
                    if let Some((at, f)) = first_use(ast, fi.val, &frozen, &[])
                        && ast.nodes[at].excl_at.is_none()
                    {
                        let (l, field) = (start(ast, at), lent[f].1.clone());
                        let w = lent[f].0.clone();
                        let what = path(ast, at).filter(|p| p.len() < w.len()).unwrap_or(w);
                        report(ast, l, &what, &field);
                        return true;
                    }
                    let mut out = Vec::new();
                    lends(ast, fi.val, &mut out);
                    for p in out {
                        lent.push((p, fi.name.clone()));
                    }
                }
            }
            _ => {}
        }
    }
    false
}
