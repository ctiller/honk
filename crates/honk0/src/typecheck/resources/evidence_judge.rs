//! Evidence covering no obligation is a compile error (proofs §4.8), judged
//! once every body is checked, on the typed copy of each function body
//! (`FnSpec::body`) and conservatively: expression evidence on what has no
//! operation that can raise one (`may_raise`), going where no refinement
//! may be (`dest_free`), covers none; statement evidence covers the
//! statement's own operation (`stmt_covers`). Generic bodies are not
//! judged: what one instance's types oblige, another's may not.

use crate::ast::*;
use crate::clone::{children, origin_of};
use crate::diag::Diagnostic;
use crate::token::{IntStorage, TType};
use std::collections::HashMap;

pub fn judge_evidence(ast: &mut Ast) {
    // (a statement evidence's `by` block, whether it covers an obligation)
    let mut stmt_ev: Vec<(NodeId, bool)> = Vec::new();
    for id in 0..ast.fnspecs.len() {
        let spec = &ast.fnspecs[id];
        let Some(body) = spec.body else { continue };
        if spec.is_fun_val || !spec.bindings.is_empty() || in_generic(ast, spec.sf) {
            continue;
        }
        let f = spec.sf;
        if let Some((at, msg)) = judge_body(ast, body, f, &mut stmt_ev) {
            report(ast, at, msg);
            return;
        }
    }
    // (one `by` after a multiple assignment covers each target's)
    if let Some(&(ev, _)) = stmt_ev.iter().find(|(_, covers)| !covers) {
        let msg = "statement evidence covers no obligation of this statement (proofs §4.8)";
        report(ast, ev, msg);
    }
}

/// Whether function `f`, or one it is nested in, is generic.
fn in_generic(ast: &Ast, f: FnId) -> bool {
    let mut c = Some(f);
    while let Some(g) = c {
        if !ast.functions[g].generics.is_empty() {
            return true;
        }
        c = ast.functions[g].outer;
    }
    false
}

fn report(ast: &mut Ast, at: NodeId, msg: &str) {
    let l = ast.nodes[at].line;
    ast.report(Diagnostic::new(l.file_idx, l.line, l.col, msg.to_owned()));
}

/// Judges the evidence in `body`: the error to report, if any.
fn judge_body(
    ast: &Ast,
    body: NodeId,
    f: FnId,
    stmt_ev: &mut Vec<(NodeId, bool)>,
) -> Option<(NodeId, &'static str)> {
    let mut stack: Vec<(NodeId, Option<NodeId>)> = vec![(body, None)];
    // (each node visited and its parent: where a block's value goes)
    let mut ups: HashMap<NodeId, NodeId> = HashMap::new();
    while let Some((n, p)) = stack.pop() {
        if let Some(p) = p {
            ups.insert(n, p);
        }
        if let Some(err) = judge_node(ast, (n, p), (f, body, &ups), stmt_ev) {
            return Some(err);
        }
        if matches!(
            ast.nodes[n].kind,
            NodeKind::FnDecl(_) | NodeKind::FunVal { .. }
        ) {
            continue; // (judged in its own specs)
        }
        let mut kids = Vec::new();
        children(ast, n, |c| kids.push(c));
        stack.extend(kids.into_iter().rev().map(|c| (c, Some(n))));
    }
    None
}

/// Judges the evidence on node `n` (its parent `p`, in function `f`'s
/// `body`), if any, noting statement evidence in `stmt_ev`.
fn judge_node(
    ast: &Ast,
    (n, p): (NodeId, Option<NodeId>),
    (f, body, ups): (FnId, NodeId, &HashMap<NodeId, NodeId>),
    stmt_ev: &mut Vec<(NodeId, bool)>,
) -> Option<(NodeId, &'static str)> {
    if let Some(obj) = untracked_discharge(ast, n) {
        return Some((
            obj,
            "discharge takes a tracked local or parameter (proofs §4.1)",
        ));
    }
    let ev = *(ast.surface.evidence_of.get(&n))
        .or_else(|| ast.surface.evidence_of.get(&origin_of(ast, n)))?;
    if ast.surface.stmt_evid.contains(&ev) {
        let covers = stmt_covers(ast, n);
        match stmt_ev.iter_mut().find(|(b, _)| *b == ev) {
            Some((_, c)) => *c |= covers,
            None => stmt_ev.push((ev, covers)),
        }
        return None;
    }
    if ast.nodes[n].expr_type.is_none() || may_raise(ast, n) {
        return None;
    }
    let target = p.is_some_and(|p| match ast.nodes[p].kind {
        NodeKind::Assign { lhs, .. } | NodeKind::IncDec { lhs, .. } => lhs == n,
        _ => false,
    });
    if target || p.is_some_and(|p| dest_free(ast, n, p, (f, body, ups))) {
        return Some((
            ev,
            "evidence covers no obligation: nothing here demands it (proofs §4.8)",
        ));
    }
    None
}

/// `discharge p;`, the call `p.#discharge()` (erase_proofs/scope.rs), of
/// a `p` not tracked: that `p`.
fn untracked_discharge(ast: &Ast, n: NodeId) -> Option<NodeId> {
    if !crate::erase_proofs::is_discharge_call(ast, n) {
        return None;
    }
    let NodeKind::Call { callee, .. } = ast.nodes[n].kind else {
        return None;
    };
    let NodeKind::Dot { obj, .. } = ast.nodes[callee].kind else {
        return None;
    };
    let t = ast.nodes[obj].expr_type?;
    (!super::is_linear(ast, t)).then_some(obj)
}

/// Whether a statement's own operation has an obligation (§4.8): an
/// assignment over a tracked place discharges it, writing a field of a
/// struct with an invariant obliges it, and integer arithmetic may
/// overflow or divide by zero.
fn stmt_covers(ast: &Ast, n: NodeId) -> bool {
    match ast.nodes[n].kind {
        NodeKind::Assign { op, lhs, .. } => {
            let t = ast.nodes[lhs].expr_type;
            if matches!(op, TType::Assign | TType::DotAssign) {
                return t.is_none_or(|t| super::is_linear(ast, t)) || in_invariant_struct(ast, lhs);
            }
            let op = match op {
                TType::PlusEq => TType::Plus,
                TType::MinusEq => TType::Minus,
                TType::MulEq => TType::Mul,
                TType::DivEq => TType::Div,
                TType::ModEq => TType::Mod,
                _ => TType::Eof,
            };
            arith_ob(ast, t, op) || in_invariant_struct(ast, lhs)
        }
        NodeKind::IncDec { lhs, .. } => {
            arith_ob(ast, ast.nodes[lhs].expr_type, TType::Plus) || in_invariant_struct(ast, lhs)
        }
        _ => true,
    }
}

/// Whether place `e` is a field of a struct with an invariant, which
/// writing it obliges.
fn in_invariant_struct(ast: &Ast, e: NodeId) -> bool {
    match ast.nodes[e].kind {
        NodeKind::Dot { obj, .. } => {
            if let Some(t) = ast.nodes[obj].expr_type
                && let TypeKind::Struct { st, .. } = ast.types[strip_ref(ast, t)].kind
                && ast.surface.invariant_structs.contains(&st)
            {
                return true;
            }
            in_invariant_struct(ast, obj)
        }
        NodeKind::Index { obj, .. } => in_invariant_struct(ast, obj),
        _ => false,
    }
}

fn strip_ref(ast: &Ast, t: TypeId) -> TypeId {
    match ast.types[t].kind {
        TypeKind::Ref { sub, .. } => sub,
        _ => t,
    }
}

/// Whether integer arithmetic `op` on type `t` carries an obligation
/// (language §6.2, proofs §4.6); true where `t` is not known.
fn arith_ob(ast: &Ast, t: Option<TypeId>, op: TType) -> bool {
    let Some(t) = t else { return true };
    match ast.types[t].kind {
        TypeKind::PrimInt(s) => match op {
            TType::Div | TType::Mod => true,
            TType::Plus | TType::Minus | TType::Mul => !matches!(
                s,
                IntStorage::U8 | IntStorage::U16 | IntStorage::U32 | IntStorage::U64
            ),
            _ => false,
        },
        TypeKind::PrimFloat { .. } | TypeKind::PrimBool => false,
        _ => true,
    }
}

/// Whether evaluating `e` may raise an obligation; true for what is not
/// known to raise none.
fn may_raise(ast: &Ast, e: NodeId) -> bool {
    let t = ast.nodes[e].expr_type;
    match &ast.nodes[e].kind {
        NodeKind::IntLit { .. }
        | NodeKind::FltLit { .. }
        | NodeKind::StrLit { .. }
        | NodeKind::BoolLit(_)
        | NodeKind::NullLit
        | NodeKind::SelfRef
        | NodeKind::Ident { .. } => false,
        NodeKind::Dot { obj, .. } => may_raise(ast, *obj),
        // (converting a value to a refined field or element raises one)
        NodeKind::StructLit { inits, .. } => {
            t.is_none_or(|t| checked_inside(ast, t, 0))
                || inits.iter().any(|i| may_raise(ast, i.val))
        }
        NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            cap_expr,
        } => {
            t.is_none_or(|t| checked_inside(ast, t, 0))
                || fill_val.is_some()
                || fill_count.is_some()
                || cap_expr.is_some()
                || elems.iter().any(|&x| may_raise(ast, x))
        }
        NodeKind::Unary { op, expr } => {
            (*op == TType::Minus && arith_ob(ast, t, TType::Minus)) || may_raise(ast, *expr)
        }
        NodeKind::Binary { op, lhs, rhs } => {
            let quiet = quiet_op(*op)
                || (matches!(op, TType::Plus | TType::Minus | TType::Mul)
                    && !arith_ob(ast, t, *op));
            !quiet || may_raise(ast, *lhs) || may_raise(ast, *rhs)
        }
        NodeKind::Call { callee, args, .. } => call_raises(ast, e, *callee, args),
        _ => true,
    }
}

/// The function call `p` calls, if known.
fn callee_of(ast: &Ast, p: NodeId) -> Option<FnId> {
    let node = &ast.nodes[p];
    let spec_fn = || {
        let spec = node.call_info.as_ref()?.spec?;
        Some(ast.fnspecs[spec].sf)
    };
    node.fnref
        .or_else(spec_fn)
        .filter(|&cf| cf < ast.functions.len())
}

/// Whether call `e` may raise an obligation: one not known to call a
/// function with neither a `requires`, a `decreases`, nor a refined or
/// limited parameter, or whose callee or arguments may raise one. (A
/// call's evidence covers its `requires` and arguments, never the callee's
/// body.)
fn call_raises(ast: &Ast, e: NodeId, callee: NodeId, args: &[NodeId]) -> bool {
    let Some(cf) = callee_of(ast, e) else {
        return true;
    };
    let fd = &ast.functions[cf];
    // (a checked call's twin checks its callee's `requires`, runtime_checks.rs)
    fd.name.contains("#rc")
        || in_generic(ast, cf)
        || ast.surface.refined_params.contains(&cf)
        || fd
            .params
            .iter()
            .any(|p| !p.ty.is_some_and(|t| param_free(ast, t)))
        || !ast.surface.quiet_calls.contains(&cf)
        || may_raise(ast, callee)
        || args.iter().any(|&a| may_raise(ast, a))
}

/// Operators no operand values make fail (language §6.2: shift counts are
/// masked).
fn quiet_op(op: TType) -> bool {
    matches!(
        op,
        TType::Eq
            | TType::Neq
            | TType::Lt
            | TType::Gt
            | TType::LtEq
            | TType::GtEq
            | TType::AndAnd
            | TType::OrOr
            | TType::BitAnd
            | TType::BitOr
            | TType::Xor
            | TType::Shl
            | TType::Shr
    )
}

/// Whether converting `e`'s value where it goes (its parent `p`, in
/// function `f`'s `body`) has no obligation: a `let` with no declared type,
/// an argument of a function with no refined or limited parameter, an
/// operator's operand, an unrefined place's assignment, a statement of a
/// block, or a return or the body's tail where `f`'s result is neither
/// refined nor limited.
fn dest_free(
    ast: &Ast,
    e: NodeId,
    p: NodeId,
    (f, body, ups): (FnId, NodeId, &HashMap<NodeId, NodeId>),
) -> bool {
    // (another block's value, or an `if`'s, goes where the block's does)
    let onward = || {
        ups.get(&p)
            .is_some_and(|&q| dest_free(ast, p, q, (f, body, ups)))
    };
    match &ast.nodes[p].kind {
        NodeKind::VarDecl {
            ty: None, names, ..
        } => names.len() == 1 && user_name(&names[0]),
        NodeKind::Block { tail, .. } => {
            *tail != Some(e)
                || if p == body {
                    ast.surface.free_results.contains(&f)
                } else {
                    onward()
                }
        }
        NodeKind::IfExpr { cond, .. } => *cond == e || onward(),
        // (an arm's value goes where the match's does)
        NodeKind::MatchExpr { scrutinee, .. } => *scrutinee != e && onward(),
        NodeKind::Call { .. } => {
            callee_of(ast, p).is_some_and(|cf| !ast.surface.refined_params.contains(&cf))
        }
        NodeKind::Binary { .. } | NodeKind::Unary { .. } => true,
        NodeKind::Return { vals, from, .. } => {
            vals.len() == 1
                && if from.is_empty() {
                    ast.surface.free_results.contains(&f)
                } else {
                    // (`return … from g`: g's result)
                    ast.surface
                        .return_from
                        .get(&origin_of(ast, p))
                        .is_some_and(|g| ast.surface.free_results.contains(g))
                }
        }
        NodeKind::Assign { op, lhs, rhs } => {
            let lhs = *lhs;
            *rhs == e
                && matches!(op, TType::Assign | TType::DotAssign)
                && !in_invariant_struct(ast, lhs)
                && ast.nodes[lhs]
                    .expr_type
                    .is_some_and(|t| conv_free(ast, t) && !super::is_linear(ast, strip_ref(ast, t)))
        }
        _ => false,
    }
}

/// Whether converting a value to type `t` has no obligation: `t` is known,
/// was not refined, and is neither a limited array (a capacity check,
/// language §3.3) nor a pool-relative reference, optional or not (an
/// offset check, §3.9).
fn conv_free(ast: &Ast, t: TypeId) -> bool {
    if is_rel_ref(&ast.types[t]) {
        return false;
    }
    let s = strip_ref(ast, t);
    if checked_inside(ast, t, 0) || checked_inside(ast, s, 0) {
        return false;
    }
    match &ast.types[s].kind {
        TypeKind::Unresolved { .. } | TypeKind::Generic { .. } => false,
        TypeKind::Array { akind, .. } => *akind != crate::token::ArrayKind::Limited,
        _ => true,
    }
}

/// Whether passing an argument to a parameter of type `t` has no
/// obligation: a reference, not pool-relative, binds a place (language
/// §7.2); another type as `conv_free`.
fn param_free(ast: &Ast, t: TypeId) -> bool {
    match ast.types[t].kind {
        TypeKind::Ref {
            len_storage: None, ..
        } => true,
        _ => conv_free(ast, t),
    }
}

/// Whether `name` was written in the source: a compiler-made local (`#...`)
/// may carry a refinement it checks.
fn user_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('#') && !name.starts_with('\u{1f}')
}

/// Whether converting a value to type `t` may check something, at any depth:
/// a refinement, a limited or length-typed array's capacity (language §3.3),
/// a pool-relative link's offset (§3.8), or any of these on an element, on a
/// type argument, or on a field of a struct or a variant of an enum it names,
/// not behind a reference; too deep counts.
fn checked_inside(ast: &Ast, t: TypeId, depth: usize) -> bool {
    if depth > 8 || ast.surface.refined_types.contains(&t) {
        return true;
    }
    match &ast.types[t].kind {
        TypeKind::Refined { .. } => true,
        TypeKind::Array {
            akind,
            sub,
            len_storage,
            ..
        } => {
            *akind == crate::token::ArrayKind::Limited
                || len_storage.is_some()
                || checked_inside(ast, *sub, depth + 1)
        }
        // (binding a place converts nothing, language §7.2)
        TypeKind::Ref { len_storage, .. } => len_storage.is_some(),
        TypeKind::Slice { sub } => checked_inside(ast, *sub, depth + 1),
        // (a generic's field of type T is checked as the argument is)
        TypeKind::Struct { st, args, .. } => {
            args.iter().any(|&a| checked_inside(ast, a, depth + 1))
                || ast.structs.get(*st).is_none_or(|sd| {
                    sd.fields
                        .iter()
                        .any(|f| f.ty.is_none_or(|ft| checked_inside(ast, ft, depth + 1)))
                })
        }
        TypeKind::Enum { en, args, .. } => {
            args.iter().any(|&a| checked_inside(ast, a, depth + 1))
                || ast.enums.get(*en).is_none_or(|ed| {
                    ed.variants.iter().any(|v| {
                        v.fields
                            .iter()
                            .any(|f| f.ty.is_none_or(|ft| checked_inside(ast, ft, depth + 1)))
                    })
                })
        }
        TypeKind::Variant { adt, .. } => checked_inside(ast, *adt, depth + 1),
        _ => false,
    }
}
