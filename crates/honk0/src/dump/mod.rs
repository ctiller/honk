use std::fmt::Write;

use crate::ast::*;
use crate::token::{ArrayKind, TType};

pub mod decl;
pub mod expr;

pub use decl::*;
pub use expr::*;

pub fn escape_string(s: &mut String, v: impl AsRef<[u8]>, quote: char) {
    let v = v.as_ref();
    s.push(quote);
    for chunk in v.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\n' => s.push_str("\\n"),
                '\t' => s.push_str("\\t"),
                '\r' => s.push_str("\\r"),
                '\0' => s.push_str("\\0"),
                '\\' => s.push_str("\\\\"),
                '"' => s.push_str("\\\""),
                '\'' => s.push_str("\\\'"),
                _ if (c as u32) < 32 || c as u32 == 127 => {
                    let _ = write!(s, "\\x{:02x}", c as u32);
                }
                _ => s.push(c),
            }
        }
        for &b in chunk.invalid() {
            let _ = write!(s, "\\x{b:02x}");
        }
    }
    s.push(quote);
}

pub(crate) fn comma(s: &mut String, i: usize) {
    if i > 0 {
        s.push_str(", ");
    }
}

pub(crate) fn indent(s: &mut String, ind: usize) {
    for _ in 0..ind {
        s.push_str("    ");
    }
}

pub(crate) fn nl(s: &mut String, ind: usize) {
    s.push('\n');
    indent(s, ind);
}

pub fn dump_generics(ast: &Ast, s: &mut String, generics: &[GenericParam]) {
    if generics.is_empty() {
        return;
    }
    s.push('<');
    for (i, g) in generics.iter().enumerate() {
        comma(s, i);
        s.push_str(&g.name);
        if let Some(bound) = g.bound {
            s.push_str(": ");
            dump_type(ast, bound, s, usize::MAX);
        }
    }
    s.push('>');
}

pub(crate) fn dump_type_list(ast: &Ast, s: &mut String, ts: &[TypeId], limit: usize) {
    for (i, &t) in ts.iter().enumerate() {
        comma(s, i);
        dump_type(ast, t, s, limit);
    }
}

fn chain_has_rs(ast: &Ast, mut tid: TypeId) -> bool {
    loop {
        let t = &ast.types[tid];
        if matches!(t.kind, TypeKind::Ref { .. } | TypeKind::Slice { .. }) {
            return true;
        }
        if let TypeKind::Array { sub, .. } = t.kind {
            tid = sub;
        } else {
            return false;
        }
    }
}

pub fn dump_type(ast: &Ast, tid: TypeId, s: &mut String, limit: usize) {
    dump_type_inner(ast, tid, s, limit, false);
}

pub(crate) fn dump_type_inner(ast: &Ast, tid: TypeId, s: &mut String, limit: usize, skip_cq: bool) {
    if s.len() >= limit {
        return;
    }
    let t = &ast.types[tid];
    if t.cq && !skip_cq {
        s.push_str("const ");
    }
    // A reference's right (language §9.6) is part of its type.
    if matches!(t.kind, TypeKind::Ref { .. }) {
        if t.excl {
            s.push_str("excl ");
        } else if ast.surface.append_refs.contains(&tid) {
            s.push_str("append ");
        }
    }
    let sub_dump = |ast: &Ast, inner_id: TypeId, s: &mut String| {
        let inner = &ast.types[inner_id];
        let p = matches!(inner.kind, TypeKind::Fn { .. } | TypeKind::Refined { .. })
            || inner.cq
            || inner.ix.is_some()
            || (t.cq && chain_has_rs(ast, inner_id));
        if p {
            s.push('(');
        }
        dump_type(ast, inner_id, s, limit);
        if p {
            s.push(')');
        }
    };
    let args_dump = |ast: &Ast, args: &[TypeId], s: &mut String| {
        if !args.is_empty() {
            s.push('<');
            dump_type_list(ast, s, args, limit);
            s.push('>');
        }
    };

    match &t.kind {
        TypeKind::PrimInt(storage) => {
            s.push_str(storage.name());
            if let Some(ix) = &t.ix {
                s.push_str(if ix.upto { " upto " } else { " in " });
                s.push_str(&ix.name);
            }
        }
        TypeKind::PrimFloat { is_f32 } => s.push_str(if *is_f32 { "f32" } else { "f64" }),
        TypeKind::PrimBool => s.push_str("bool"),
        TypeKind::Void => s.push_str("void"),
        TypeKind::Struct { st, args, .. } => {
            s.push_str(&ast.structs[*st].qname);
            args_dump(ast, args, s);
        }
        TypeKind::Enum {
            en, args, varmode, ..
        } => {
            s.push_str(&ast.enums[*en].qname);
            args_dump(ast, args, s);
            if *varmode {
                s.push_str("..");
            }
        }
        TypeKind::Generic {
            name,
            args,
            varmode,
            ..
        }
        | TypeKind::Unresolved {
            name,
            args,
            varmode,
            ..
        } => {
            s.push_str(name);
            args_dump(ast, args, s);
            if *varmode {
                s.push_str("..");
            }
        }
        TypeKind::Fn {
            has_sig,
            args,
            rets,
        } => {
            s.push_str("fn");
            if *has_sig {
                s.push('(');
                dump_type_list(ast, s, args, limit);
                s.push(')');
                if !rets.is_empty() {
                    s.push_str(" -> ");
                    if rets.len() > 1 {
                        s.push('(');
                    }
                    dump_type_list(ast, s, rets, limit);
                    if rets.len() > 1 {
                        s.push(')');
                    }
                }
            }
        }
        TypeKind::Array {
            akind,
            sub,
            size_expr,
            len_storage,
            size,
        } => {
            sub_dump(ast, *sub, s);
            match akind {
                ArrayKind::Fixed => {
                    s.push('[');
                    if let Some(se) = size_expr {
                        dump_node(ast, *se, s, 0, false);
                    } else {
                        let _ = write!(s, "{size}");
                    }
                    s.push(']');
                }
                ArrayKind::Var => {
                    s.push('[');
                    if let Some(ls) = len_storage {
                        s.push_str(ls.name());
                    }
                    s.push(']');
                }
                ArrayKind::Limited => {
                    s.push_str("[..");
                    if let Some(se) = size_expr {
                        dump_node(ast, *se, s, 0, false);
                    }
                    s.push(']');
                }
                ArrayKind::Grow => s.push_str("[>..]"),
                ArrayKind::GrowShrink => s.push_str("[>..<]"),
            }
        }
        TypeKind::Slice { sub } => {
            sub_dump(ast, *sub, s);
            s.push_str("[:]");
        }
        TypeKind::Ref {
            sub,
            optional,
            len_storage,
            pool_name,
            ..
        } => {
            sub_dump(ast, *sub, s);
            if let Some(ls) = len_storage {
                s.push_str("&<");
                s.push_str(ls.name());
                if !pool_name.is_empty() {
                    s.push_str(" in ");
                    s.push_str(pool_name);
                }
                s.push('>');
                if *optional {
                    s.push('?');
                }
            } else {
                s.push(if *optional { '?' } else { '&' });
            }
        }
        TypeKind::Variant { adt, name, .. } => {
            sub_dump(ast, *adt, s);
            s.push('.');
            s.push_str(name);
        }
        TypeKind::Refined { base, pred } => {
            sub_dump(ast, *base, s);
            s.push_str(" where ");
            dump_node(ast, *pred, s, 0, false);
        }
    }
}

pub fn is_untyped_empty_array(ast: &Ast, tid: TypeId) -> bool {
    let t = &ast.types[tid];
    if let TypeKind::Array { akind, sub, .. } = t.kind {
        akind == ArrayKind::Fixed && matches!(ast.types[sub].kind, TypeKind::Void)
    } else {
        false
    }
}

pub fn type_str(ast: &Ast, tid: TypeId) -> String {
    if is_untyped_empty_array(ast, tid) {
        return "[]".to_string();
    }
    let mut s = String::new();
    dump_type(ast, tid, &mut s, 240);
    if s.len() > 240 {
        let mut cut = 240;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
        s.push_str("...");
    }
    s
}

pub fn multi_assign_of(ast: &Ast, nid: NodeId) -> Option<NodeId> {
    let NodeKind::Block { stmts, tail, .. } = &ast.nodes[nid].kind else {
        return None;
    };
    if stmts.is_empty() || tail.is_some() {
        return None;
    }
    let first = stmts[0];
    let NodeKind::VarDecl {
        results,
        inits,
        names,
        ..
    } = &ast.nodes[first].kind
    else {
        return None;
    };
    if !results || inits.len() != 1 || stmts.len() != names.len() + 1 {
        return None;
    }
    for &stmt in &stmts[1..] {
        if !matches!(
            &ast.nodes[stmt].kind,
            NodeKind::Assign {
                op: TType::Assign,
                ..
            }
        ) {
            return None;
        }
    }
    Some(first)
}

pub fn ends_in_block(ast: &Ast, nid: NodeId) -> bool {
    if matches!(ast.nodes[nid].kind, NodeKind::Block { .. }) && multi_assign_of(ast, nid).is_some()
    {
        return false;
    }
    match &ast.nodes[nid].kind {
        NodeKind::IfExpr { .. }
        | NodeKind::MatchExpr { .. }
        | NodeKind::EarlyBlock(_)
        | NodeKind::While { .. }
        | NodeKind::LoopExpr { .. }
        | NodeKind::ForLoop { .. }
        | NodeKind::FnDecl(_)
        | NodeKind::Block { .. }
        | NodeKind::InlineBlock { .. }
        | NodeKind::ConstFor { .. }
        | NodeKind::WithExpr { .. }
        | NodeKind::ProofBy { .. } => true,
        NodeKind::Call { trailing, .. } => trailing.is_some(),
        // Statement evidence follows the `;` (language §14.1).
        NodeKind::AssertStmt { by_block, .. } => by_block.is_some(),
        NodeKind::ContractStmt(c) => matches!(ast.nodes[c.expr].kind, NodeKind::ProofBy { .. }),
        NodeKind::Defer(b) => match &ast.nodes[*b].kind {
            NodeKind::Block { stmts, tail, .. } => {
                stmts.len() != 1 || tail.is_some() || ends_in_block(ast, stmts[0])
            }
            _ => ends_in_block(ast, *b),
        },
        _ => false,
    }
}

pub fn written_node(ast: &Ast, mut nid: NodeId, written_only: bool) -> NodeId {
    if !written_only {
        return nid;
    }
    loop {
        let node = &ast.nodes[nid];
        if let NodeKind::AsCast { expr, .. } = node.kind
            && node.implicit
        {
            nid = expr;
            continue;
        }
        if let NodeKind::Unary { expr, .. } = node.kind
            && node.synth
        {
            nid = expr;
            continue;
        }
        return nid;
    }
}
