use std::fmt::Write;

use crate::ast::ir::RU_SLICES;
use crate::ast::*;

use super::decl::{dump_decl_node, dump_handler_member};
use super::{
    comma, dump_type, dump_type_list, ends_in_block, escape_string, multi_assign_of, nl,
    written_node,
};

pub fn dump_operand(
    ast: &Ast,
    s: &mut String,
    nid: NodeId,
    ind: usize,
    postfix: bool,
    written_only: bool,
) {
    let nid = written_node(ast, nid, written_only);
    let node = &ast.nodes[nid];
    let parens = ends_in_block(ast, nid)
        || matches!(
            node.kind,
            NodeKind::StructLit { .. }
                | NodeKind::Return { .. }
                | NodeKind::Break(_)
                | NodeKind::Continue
        )
        || (postfix
            && matches!(
                node.kind,
                NodeKind::Unary { .. } | NodeKind::IntLit { .. } | NodeKind::FltLit { .. }
            ));
    if parens {
        s.push('(');
    }
    dump_node(ast, nid, s, ind, written_only);
    if parens {
        s.push(')');
    }
}

/// A block `{ stmts tail }`.
pub fn dump_block(
    ast: &Ast,
    stmts: &[NodeId],
    tail: Option<NodeId>,
    s: &mut String,
    ind: usize,
    written_only: bool,
) {
    s.push('{');
    dump_block_body(ast, stmts, tail, s, ind, written_only);
}

fn dump_block_body(
    ast: &Ast,
    stmts: &[NodeId],
    tail: Option<NodeId>,
    s: &mut String,
    ind: usize,
    written_only: bool,
) {
    for &st in stmts {
        nl(s, ind + 1);
        dump_node(ast, st, s, ind + 1, written_only);
        if !ends_in_block(ast, st) {
            s.push(';');
        }
    }
    if let Some(t) = tail {
        nl(s, ind + 1);
        dump_node(ast, t, s, ind + 1, written_only);
    }
    nl(s, ind);
    s.push('}');
}

pub fn dump_arms(ast: &Ast, arms: &[MatchArm], s: &mut String, ind: usize, written_only: bool) {
    for arm in arms {
        nl(s, ind + 1);
        if let Some(exp) = arm.expansion {
            dump_node(ast, exp, s, ind + 1, written_only);
            s.push(',');
            continue;
        }
        if let Some(pat) = &arm.pat {
            if pat.is_wildcard {
                s.push('_');
            }
            for (i, pi) in pat.items.iter().enumerate() {
                comma(s, i);
                dump_node(ast, pi.lo, s, ind, written_only);
                if let Some(hi) = pi.hi {
                    s.push_str("..");
                    dump_node(ast, hi, s, ind, written_only);
                }
            }
            if !pat.binder.is_empty() {
                s.push_str(if pat.by_ref { " &" } else { " " });
                s.push_str(&pat.binder);
            }
        }
        s.push_str(" => ");
        if let Some(body_id) = arm.body {
            let body_node = &ast.nodes[body_id];
            let is_vbreak = matches!(body_node.kind, NodeKind::Break(None));
            let is_vret = matches!(&body_node.kind, NodeKind::Return { vals, from, .. } if vals.is_empty() && from.is_empty());
            if is_vbreak || is_vret {
                s.push('{');
                nl(s, ind + 2);
                dump_node(ast, body_id, s, ind + 2, written_only);
                s.push(';');
                nl(s, ind + 1);
                s.push('}');
            } else if matches!(body_node.kind, NodeKind::Return { .. }) {
                s.push('(');
                dump_node(ast, body_id, s, ind + 1, written_only);
                s.push(')');
            } else {
                dump_node(ast, body_id, s, ind + 1, written_only);
            }
        }
        s.push(',');
    }
    nl(s, ind);
}

pub(crate) fn dump_params(
    ast: &Ast,
    s: &mut String,
    params: &[Param],
    ind: usize,
    written_only: bool,
) {
    for (i, p) in params.iter().enumerate() {
        comma(s, i);
        if p.is_var {
            s.push_str("var ");
        }
        s.push_str(&p.name);
        if let Some(t) = p.ty {
            s.push_str(": ");
            dump_type(ast, t, s, usize::MAX);
        }
        if let Some(dv) = p.default_val {
            s.push_str(" = ");
            dump_node(ast, dv, s, ind, written_only);
        }
    }
}

fn dump_binder(ast: &Ast, s: &mut String, tid: TypeId) {
    s.push_str(": ");
    let has_ix = ast.types[tid].ix.is_some();
    if has_ix {
        s.push('(');
    }
    dump_type(ast, tid, s, usize::MAX);
    if has_ix {
        s.push(')');
    }
}

fn is_def_arg(node: &Node, i: usize) -> bool {
    matches!(&node.call_info, Some(ci) if ci.n_defaults > 0 && i >= ci.first_default && i < ci.first_default + ci.n_defaults)
}

fn cat_flt(s: &mut String, v: f64) {
    if v.is_nan() {
        s.push_str("nan");
    } else if v.is_infinite() {
        s.push_str(if v > 0.0 { "inf" } else { "-inf" });
    } else {
        let mut fs = String::new();
        let _ = write!(fs, "{v}");
        if !fs.contains('.') && !fs.contains('e') && !fs.contains('E') {
            fs.push_str(".0");
        }
        s.push_str(&fs);
    }
}

pub fn dump_node(ast: &Ast, nid: NodeId, s: &mut String, ind: usize, written_only: bool) {
    let nid = written_node(ast, nid, written_only);
    if written_only && let Some(name) = ast.surface.written_callee.get(&nid) {
        s.push_str(name);
        return;
    }
    let node = &ast.nodes[nid];

    match &node.kind {
        NodeKind::Block { stmts, tail, .. } => {
            if let Some(vd_id) = multi_assign_of(ast, nid) {
                let NodeKind::VarDecl { inits, .. } = &ast.nodes[vd_id].kind else {
                    unreachable!()
                };
                for (i, &st) in stmts.iter().enumerate().skip(1) {
                    comma(s, i - 1);
                    if let NodeKind::Assign { lhs, .. } = ast.nodes[st].kind {
                        dump_node(ast, lhs, s, ind, written_only);
                    }
                }
                s.push_str(" = ");
                dump_node(ast, inits[0], s, ind, written_only);
                return;
            }
            s.push('{');
            dump_block_body(ast, stmts, *tail, s, ind, written_only);
        }
        NodeKind::IntLit { val, attr, is_uns } => {
            if !attr.is_empty() {
                s.push_str(attr);
            } else if *is_uns {
                let _ = write!(s, "{}", *val as u64);
            } else {
                let _ = write!(s, "{val}");
            }
        }
        NodeKind::FltLit { val, attr } => {
            if !attr.is_empty() {
                s.push_str(attr);
            } else {
                cat_flt(s, *val);
            }
        }
        NodeKind::BoolLit(val) => s.push_str(if *val { "true" } else { "false" }),
        NodeKind::StrLit { val, .. } => escape_string(s, val, '"'),
        NodeKind::NullLit => s.push_str("null"),
        NodeKind::SelfRef => s.push_str("self"),
        NodeKind::Ident { name, .. } => s.push_str(name),
        NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            cap_expr,
        } => {
            s.push('[');
            if let Some(cap) = cap_expr {
                s.push_str("..");
                dump_node(ast, *cap, s, ind, written_only);
            } else if let Some(fv) = fill_val {
                dump_node(ast, *fv, s, ind, written_only);
                s.push_str("; ");
                if let Some(fc) = fill_count {
                    dump_node(ast, *fc, s, ind, written_only);
                }
            } else {
                for (i, &elem) in elems.iter().enumerate() {
                    comma(s, i);
                    dump_node(ast, elem, s, ind, written_only);
                }
            }
            s.push(']');
        }
        NodeKind::StructLit {
            ty,
            inits,
            default_all,
        } => {
            dump_type(ast, *ty, s, usize::MAX);
            s.push_str(" { ");
            for (i, init) in inits.iter().enumerate() {
                comma(s, i);
                if !init.name.is_empty() {
                    s.push_str(&init.name);
                    s.push_str(": ");
                }
                dump_node(ast, init.val, s, ind, written_only);
            }
            if *default_all {
                s.push_str(if inits.is_empty() { ".." } else { ", .." });
            }
            s.push_str(if inits.is_empty() && !*default_all {
                "}"
            } else {
                " }"
            });
        }
        NodeKind::ConstFor {
            names,
            source,
            source_at: _,
            constants,
            types,
            inits,
            arms,
            arm_fragments,
            body,
        } => {
            s.push_str("const for <");
            for (i, name) in names.iter().enumerate() {
                comma(s, i);
                s.push_str(name);
            }
            s.push_str("> in ");
            match source {
                ExpansionSource::Constants => {
                    s.push('[');
                    for (i, &c) in constants.iter().enumerate() {
                        comma(s, i);
                        dump_node(ast, c, s, ind, written_only);
                    }
                    s.push(']');
                }
                ExpansionSource::Fields | ExpansionSource::Variants | ExpansionSource::Types => {
                    s.push_str(match source {
                        ExpansionSource::Fields => "fields<",
                        ExpansionSource::Variants => "variants<",
                        _ => "types<",
                    });
                    dump_type_list(ast, s, types, usize::MAX);
                    s.push('>');
                }
            }
            s.push(' ');
            if let Some(b) = body {
                dump_node(ast, *b, s, ind, written_only);
            } else if *arm_fragments {
                s.push('{');
                dump_arms(ast, arms, s, ind, written_only);
                s.push('}');
            } else {
                s.push('{');
                for fi in inits {
                    nl(s, ind + 1);
                    if !fi.name.is_empty() {
                        s.push_str(&fi.name);
                        s.push_str(": ");
                    }
                    dump_node(ast, fi.val, s, ind + 1, written_only);
                    s.push(',');
                }
                nl(s, ind);
                s.push('}');
            }
        }
        NodeKind::Unary { op, expr } => {
            s.push_str(op.name());
            dump_operand(ast, s, *expr, ind, true, written_only);
        }
        NodeKind::Binary { op, lhs, rhs } => {
            s.push('(');
            dump_operand(ast, s, *lhs, ind, false, written_only);
            s.push(' ');
            s.push_str(op.name());
            s.push(' ');
            dump_operand(ast, s, *rhs, ind, false, written_only);
            s.push(')');
        }
        NodeKind::Dot { obj, name, .. } => {
            dump_operand(ast, s, *obj, ind, true, written_only);
            s.push('.');
            s.push_str(name);
        }
        NodeKind::Call {
            callee,
            tyargs,
            args,
            trailing,
        } => {
            if ast.surface.fliterals.contains(&nid) {
                dump_fliteral(ast, s, args, ind, written_only);
                return;
            }
            dump_operand(ast, s, *callee, ind, true, written_only);
            if !tyargs.is_empty() {
                s.push('<');
                dump_type_list(ast, s, tyargs, usize::MAX);
                s.push('>');
            }
            s.push('(');
            let mut first = true;
            for (i, &arg) in args.iter().enumerate() {
                if written_only && is_def_arg(node, i) {
                    continue;
                }
                if !first {
                    s.push_str(", ");
                }
                first = false;
                dump_node(ast, arg, s, ind, written_only);
            }
            s.push(')');
            if let Some(tr) = trailing {
                s.push(' ');
                dump_node(ast, *tr, s, ind, written_only);
            }
        }
        NodeKind::Index { obj, idx } => {
            dump_operand(ast, s, *obj, ind, true, written_only);
            s.push('[');
            dump_node(ast, *idx, s, ind, written_only);
            s.push(']');
        }
        NodeKind::SliceExpr {
            obj,
            lo,
            hi,
            lo_from_end,
            hi_from_end,
        } => {
            dump_operand(ast, s, *obj, ind, true, written_only);
            s.push('[');
            if let Some(l) = lo {
                if *lo_from_end {
                    s.push('^');
                }
                dump_node(ast, *l, s, ind, written_only);
            }
            s.push_str("..");
            if let Some(h) = hi {
                if *hi_from_end {
                    s.push('^');
                }
                dump_node(ast, *h, s, ind, written_only);
            }
            s.push(']');
        }
        NodeKind::AsCast {
            expr,
            ty,
            unchecked,
        } => {
            s.push('(');
            dump_operand(ast, s, *expr, ind, true, written_only);
            s.push_str(if *unchecked { " as! " } else { " as " });
            dump_type(ast, *ty, s, usize::MAX);
            s.push(')');
        }
        NodeKind::RangeExpr { lo, hi } => {
            dump_operand(ast, s, *lo, ind, false, written_only);
            s.push_str("..");
            dump_operand(ast, s, *hi, ind, false, written_only);
        }
        NodeKind::IfExpr {
            cond,
            then_b,
            else_b,
        } => {
            s.push_str("if ");
            dump_operand(ast, s, *cond, ind, false, written_only);
            s.push(' ');
            dump_node(ast, *then_b, s, ind, written_only);
            if let Some(eb) = else_b {
                s.push_str(" else ");
                dump_node(ast, *eb, s, ind, written_only);
            }
        }
        NodeKind::MatchExpr { scrutinee, arms } => {
            s.push_str("match ");
            dump_operand(ast, s, *scrutinee, ind, false, written_only);
            s.push_str(" {");
            dump_arms(ast, arms, s, ind, written_only);
            s.push('}');
        }
        NodeKind::EarlyBlock(body) => {
            s.push_str("block ");
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::While { cond, body } => {
            s.push_str("while ");
            dump_operand(ast, s, *cond, ind, false, written_only);
            s.push(' ');
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::LoopExpr { body } => {
            s.push_str("loop ");
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::ForLoop {
            by_ref,
            var,
            idx_var,
            var_type,
            idx_type,
            iter,
            body,
            ..
        } => {
            s.push_str("for ");
            if *by_ref {
                s.push('&');
            }
            s.push_str(var);
            if let Some(vt) = var_type {
                dump_binder(ast, s, *vt);
            }
            if !idx_var.is_empty() {
                s.push_str(", ");
                s.push_str(idx_var);
            }
            if let Some(it) = idx_type {
                dump_binder(ast, s, *it);
            }
            s.push_str(" in ");
            dump_operand(ast, s, *iter, ind, false, written_only);
            s.push(' ');
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::Return { vals, from, .. } => {
            let exit = from.strip_prefix('#');
            s.push_str(exit.unwrap_or("return"));
            for (i, &v) in vals.iter().enumerate() {
                s.push_str(if i > 0 { ", " } else { " " });
                dump_node(ast, v, s, ind, written_only);
            }
            if !from.is_empty() && exit.is_none() {
                s.push_str(" from ");
                s.push_str(from);
            }
        }
        NodeKind::Break(val) => {
            s.push_str("break");
            if let Some(v) = val {
                let p = matches!(&ast.nodes[*v].kind, NodeKind::Return { vals, from, .. } if !vals.is_empty() || !from.is_empty());
                s.push(' ');
                if p {
                    s.push('(');
                }
                dump_node(ast, *v, s, ind, written_only);
                if p {
                    s.push(')');
                }
            }
        }
        NodeKind::Continue => s.push_str("continue"),
        NodeKind::Defer(body) => {
            s.push_str("defer ");
            if let NodeKind::Block { stmts, tail, .. } = &ast.nodes[*body].kind
                && stmts.len() == 1
                && tail.is_none()
                && !matches!(ast.nodes[stmts[0]].kind, NodeKind::Block { .. })
            {
                dump_node(ast, stmts[0], s, ind, written_only);
                return;
            }
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::InlineBlock { sf, spec, body } => {
            let _ = write!(
                s,
                "inline {}#{} ",
                ast.functions[*sf].qname, ast.fnspecs[*spec].id
            );
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::FunVal {
            params,
            explicit_params,
            body,
        } => {
            s.push('{');
            if *explicit_params {
                s.push(' ');
                dump_params(ast, s, params, ind, written_only);
                s.push_str(" =>");
            }
            if let NodeKind::Block { stmts, tail, .. } = &ast.nodes[*body].kind {
                dump_block_body(ast, stmts, *tail, s, ind, written_only);
            } else {
                nl(s, ind + 1);
                dump_node(ast, *body, s, ind + 1, written_only);
                nl(s, ind);
                s.push('}');
            }
        }
        NodeKind::VarDecl {
            is_var,
            is_const,
            is_global,
            by_ref,
            names,
            ns,
            ty,
            inits,
            ..
        } => {
            if node.reusable != 0 {
                s.push_str(if node.reusable == RU_SLICES {
                    "reusable[] "
                } else {
                    "reusable "
                });
            }
            let atomic = *is_global
                && names
                    .first()
                    .is_some_and(|n| ast.surface.atomics.contains(&Ast::qualified_name(ns, n)));
            s.push_str(if *is_const {
                "const "
            } else if atomic {
                "atomic "
            } else if *is_var {
                "var "
            } else {
                "let "
            });
            if *is_global && !ns.is_empty() {
                s.push_str(ns);
                s.push_str("::");
            }
            for (i, name) in names.iter().enumerate() {
                comma(s, i);
                s.push_str(name);
            }
            if let Some(t) = ty {
                s.push_str(": ");
                dump_type(ast, *t, s, usize::MAX);
            }
            for (i, &init) in inits.iter().enumerate() {
                s.push_str(if i > 0 {
                    ", "
                } else if *by_ref {
                    " .= "
                } else {
                    " = "
                });
                dump_node(ast, init, s, ind, written_only);
            }
        }
        NodeKind::Assign { op, lhs, rhs } => {
            dump_node(ast, *lhs, s, ind, written_only);
            s.push(' ');
            s.push_str(op.name());
            s.push(' ');
            dump_node(ast, *rhs, s, ind, written_only);
        }
        NodeKind::IncDec { op, lhs } => {
            dump_node(ast, *lhs, s, ind, written_only);
            s.push_str(op.name());
        }
        NodeKind::StructDecl(_)
        | NodeKind::EnumDecl(_)
        | NodeKind::AliasDecl(_)
        | NodeKind::FnDecl(_)
        | NodeKind::EffectDecl(_)
        | NodeKind::HandlerDecl(_) => {
            dump_decl_node(ast, nid, s, ind, written_only);
        }
        NodeKind::WithExpr {
            handler_name,
            handler_args,
            inline_members,
            is_inline,
            body,
            ..
        } => {
            s.push_str("with ");
            s.push_str(handler_name);
            if *is_inline {
                s.push_str(" {");
                for m in inline_members {
                    dump_handler_member(ast, s, m, ind, written_only);
                }
                nl(s, ind);
                s.push_str("} ");
            } else if !handler_args.is_empty() {
                s.push('(');
                for (i, &arg) in handler_args.iter().enumerate() {
                    comma(s, i);
                    dump_node(ast, arg, s, ind, written_only);
                }
                s.push_str(") ");
            } else {
                s.push(' ');
            }
            dump_node(ast, *body, s, ind, written_only);
        }
        NodeKind::ProofBy { expr, by_block } => {
            dump_node(ast, *expr, s, ind, written_only);
            s.push_str(" by ");
            dump_node(ast, *by_block, s, ind, written_only);
        }
        NodeKind::AssertStmt { expr, by_block } => {
            s.push_str("assert ");
            dump_node(ast, *expr, s, ind, written_only);
            if let Some(bb) = by_block {
                s.push_str("; by ");
                dump_node(ast, *bb, s, ind, written_only);
            }
        }
        NodeKind::ContractStmt(c) => {
            let kw = match c.kind {
                ContractKind::Requires => "requires ",
                ContractKind::Ensures => "ensures ",
                ContractKind::Decreases => "decreases ",
                ContractKind::Invariant => "invariant ",
            };
            s.push_str(kw);
            match ast.nodes[c.expr].kind {
                NodeKind::ProofBy { expr, by_block } => {
                    dump_node(ast, expr, s, ind, written_only);
                    s.push_str("; by ");
                    dump_node(ast, by_block, s, ind, written_only);
                }
                _ => dump_node(ast, c.expr, s, ind, written_only),
            }
        }
        NodeKind::CalcStmt(steps) => {
            s.push_str("calc {");
            for step in steps {
                nl(s, ind + 1);
                if let Some(lhs) = step.lhs {
                    dump_node(ast, lhs, s, ind + 1, written_only);
                    s.push(' ');
                }
                s.push_str(step.op.name());
                s.push(' ');
                dump_node(ast, step.rhs, s, ind + 1, written_only);
                s.push(';');
                if let Some(bb) = step.by_block {
                    s.push_str(" by ");
                    dump_node(ast, bb, s, ind + 1, written_only);
                }
            }
            nl(s, ind);
            s.push('}');
        }
        NodeKind::RevealStmt { is_hide, name } => {
            s.push_str(if *is_hide { "hide " } else { "reveal " });
            s.push_str(name);
        }
    }
}

/// An interpolated literal as it was written: `f"n = {n}"`.
fn dump_fliteral(ast: &Ast, s: &mut String, parts: &[NodeId], ind: usize, written_only: bool) {
    s.push_str("f\"");
    for &p in parts {
        if let NodeKind::StrLit { val, .. } = &ast.nodes[p].kind {
            let mut t = String::new();
            escape_string(&mut t, val, '"');
            let inner = &t[1..t.len() - 1];
            s.push_str(&inner.replace('{', "{{").replace('}', "}}"));
        } else {
            s.push('{');
            dump_node(ast, p, s, ind, written_only);
            s.push('}');
        }
    }
    s.push('"');
}

pub fn expr_str(ast: &Ast, nid: NodeId) -> String {
    let mut s = String::new();
    dump_node(ast, nid, &mut s, 0, true);
    s
}
