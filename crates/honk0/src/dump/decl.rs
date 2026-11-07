use std::fmt::Write;

use crate::ast::*;

use super::expr::{dump_node, dump_params};
use super::{dump_generics, dump_type, dump_type_inner, dump_type_list, escape_string, nl};

pub fn dump_fields(ast: &Ast, fields: &[Field], s: &mut String, ind: usize, written_only: bool) {
    for f in fields {
        nl(s, ind + 1);
        if f.is_pad {
            s.push_str("pad");
            if f.pad_size >= 0 {
                s.push(' ');
                let _ = write!(s, "{}", f.pad_size);
            }
        } else {
            let is_sugar = f.is_const && f.ty.is_some_and(|ty| ast.types[ty].cq);
            if f.is_const {
                s.push_str(if is_sugar { "const " } else { "let " });
            }
            s.push_str(&f.name);
            s.push_str(": ");
            if let Some(ty) = f.ty {
                if is_sugar {
                    dump_type_inner(ast, ty, s, usize::MAX, true);
                } else {
                    dump_type(ast, ty, s, usize::MAX);
                }
            }
            if let Some(dv) = f.default_val {
                s.push_str(" = ");
                dump_node(ast, dv, s, ind + 1, written_only);
            }
        }
        s.push(',');
    }
}

fn dump_eff_member(ast: &Ast, s: &mut String, m: &EffectMember, ind: usize, written_only: bool) {
    nl(s, ind + 1);
    s.push_str(if m.is_effect { "effect " } else { "fn " });
    s.push_str(&m.name);
    dump_generics(ast, s, &m.generics);
    s.push('(');
    dump_params(ast, s, &m.params, ind + 1, written_only);
    s.push(')');
    if !m.rets.is_empty() {
        s.push_str(" -> ");
        dump_type_list(ast, s, &m.rets, usize::MAX);
    }
    if let Some(pools) = &m.excl {
        s.push_str(" excl");
        if !pools.is_empty() {
            let _ = write!(s, "({})", pools.join(", "));
        }
    }
    match m.default {
        Some(b) => {
            s.push(' ');
            dump_node(ast, b, s, ind + 1, written_only);
        }
        None => s.push(';'),
    }
}

/// A row, ` / { A, B<T> }`.
pub fn dump_row(ast: &Ast, s: &mut String, row: &[EffectRef]) {
    s.push_str(" / {");
    for (i, e) in row.iter().enumerate() {
        s.push_str(if i > 0 { ", " } else { " " });
        s.push_str(&Ast::qualified_name(&e.ns, &e.name));
        if !e.args.is_empty() {
            s.push('<');
            dump_type_list(ast, s, &e.args, usize::MAX);
            s.push('>');
        }
    }
    s.push_str(if row.is_empty() { "}" } else { " }" });
}

pub(crate) fn dump_handler_member(
    ast: &Ast,
    s: &mut String,
    m: &HandlerMember,
    ind: usize,
    written_only: bool,
) {
    nl(s, ind + 1);
    s.push_str(if m.is_effect { "effect " } else { "fn " });
    s.push_str(&m.name);
    s.push('(');
    dump_params(ast, s, &m.params, ind + 1, written_only);
    s.push_str(") ");
    dump_node(ast, m.body, s, ind + 1, written_only);
}

pub fn dump_decl_node(ast: &Ast, nid: NodeId, s: &mut String, ind: usize, written_only: bool) {
    let node = &ast.nodes[nid];
    match &node.kind {
        NodeKind::StructDecl(st_id) => {
            let st = &ast.structs[*st_id];
            if st.is_root {
                s.push_str("root ");
            }
            s.push_str("struct ");
            s.push_str(&st.qname);
            dump_generics(ast, s, &st.generics);
            s.push_str(" {");
            dump_fields(ast, &st.fields, s, ind, written_only);
            nl(s, ind);
            s.push('}');
        }
        NodeKind::EnumDecl(en_id) => {
            let en = &ast.enums[*en_id];
            s.push_str("enum ");
            s.push_str(&en.qname);
            dump_generics(ast, s, &en.generics);
            s.push_str(" {");
            for v in &en.variants {
                nl(s, ind + 1);
                s.push_str(&v.name);
                if v.has_payload {
                    s.push_str(" {");
                    dump_fields(ast, &v.fields, s, ind + 1, written_only);
                    nl(s, ind + 1);
                    s.push('}');
                }
                s.push(',');
            }
            nl(s, ind);
            s.push('}');
        }
        NodeKind::AliasDecl(al_id) => {
            let al = &ast.aliases[*al_id];
            s.push_str("type ");
            s.push_str(&al.qname);
            s.push_str(" = ");
            dump_type(ast, al.ty, s, usize::MAX);
            s.push(';');
        }
        NodeKind::FnDecl(fn_id) => {
            let sf = &ast.functions[*fn_id];
            if sf.is_export {
                s.push_str("export ");
                if sf.cname != sf.name {
                    escape_string(s, &sf.cname, '"');
                    s.push(' ');
                }
            }
            if sf.is_extern && sf.dylib.is_empty() {
                s.push_str("extern ");
            }
            let outer_cf = sf.outer.is_some_and(|out| ast.functions[out].checkfree);
            if sf.checkfree && !(sf.is_nested && outer_cf) {
                s.push_str("verified(checkfree) ");
            }
            let program = ast.surface.programs.get(fn_id);
            s.push_str(if program.is_some() { "program " } else { "fn " });
            s.push_str(if sf.is_nested { &sf.name } else { &sf.qname });
            dump_generics(ast, s, &sf.generics);
            s.push('(');
            let main_args = ast.surface.main_args.get(fn_id);
            match main_args {
                Some((p, _)) => dump_params(ast, s, std::slice::from_ref(p), ind, written_only),
                None => dump_params(ast, s, &sf.params, ind, written_only),
            }
            s.push(')');
            if sf.has_rets {
                s.push_str(" -> ");
                dump_type_list(ast, s, &sf.rets, usize::MAX);
            }
            if sf.has_effect_row || program.is_some() {
                dump_row(ast, s, &sf.effects);
            }
            if let Some(Some(n)) = program {
                s.push_str(" stack(");
                dump_node(ast, *n, s, ind, written_only);
                s.push(')');
            }
            if let (Some((_, decl)), Some(body)) = (main_args, sf.body)
                && let NodeKind::Block { stmts, tail, .. } = &ast.nodes[body].kind
            {
                let stmts: Vec<NodeId> = stmts.iter().copied().filter(|n| n != decl).collect();
                s.push(' ');
                super::expr::dump_block(ast, &stmts, *tail, s, ind, written_only);
                return;
            }
            if sf.is_extern {
                if sf.cname != sf.name {
                    s.push_str(" = ");
                    escape_string(s, &sf.cname, '"');
                }
                s.push(';');
            } else if let Some(body) = sf.body {
                s.push(' ');
                dump_node(ast, body, s, ind, written_only);
            }
        }
        NodeKind::EffectDecl(eff_id) => {
            let eff = &ast.effects[*eff_id];
            s.push_str("capability ");
            s.push_str(&eff.qname);
            dump_generics(ast, s, &eff.generics);
            s.push_str(" {");
            for m in &eff.members {
                dump_eff_member(ast, s, m, ind, written_only);
            }
            nl(s, ind);
            s.push('}');
        }
        NodeKind::HandlerDecl(hid) => {
            let h = &ast.handlers[*hid];
            if h.is_default {
                return;
            }
            s.push_str("handler ");
            s.push_str(&h.qname);
            dump_generics(ast, s, &h.generics);
            s.push('(');
            dump_params(ast, s, &h.params, ind, written_only);
            s.push(')');
            if !h.effect_name.is_empty() {
                s.push_str(" for ");
                s.push_str(&h.effect_name);
                if !h.effect_args.is_empty() {
                    s.push('<');
                    dump_type_list(ast, s, &h.effect_args, usize::MAX);
                    s.push('>');
                }
            }
            s.push_str(" {");
            for m in &h.members {
                dump_handler_member(ast, s, m, ind, written_only);
            }
            nl(s, ind);
            s.push('}');
        }
        _ => {}
    }
}

pub fn dump_ast(ast: &Ast, s: &mut String) {
    let mut open_lib = String::new();
    for &d in &ast.topdecls {
        if ast.prelude_file == Some(ast.nodes[d].line.file_idx) {
            continue;
        }
        let lib = match &ast.nodes[d].kind {
            NodeKind::FnDecl(fn_id) if !ast.functions[*fn_id].dylib.is_empty() => {
                ast.functions[*fn_id].dylib.as_str()
            }
            _ => "",
        };
        if !open_lib.is_empty() && lib != open_lib {
            s.push_str("}\n");
            open_lib.clear();
        }
        if !lib.is_empty() && open_lib.is_empty() {
            s.push_str("extern ");
            escape_string(s, lib, '"');
            s.push_str(" {\n");
            open_lib = lib.to_string();
        }
        if !open_lib.is_empty() {
            s.push_str("    ");
        }
        if matches!(&ast.nodes[d].kind, NodeKind::HandlerDecl(h) if ast.handlers[*h].is_default) {
            continue;
        }
        dump_node(ast, d, s, 0, false);
        if matches!(ast.nodes[d].kind, NodeKind::VarDecl { .. }) {
            s.push(';');
        }
        s.push('\n');
    }
    let mut groups: Vec<_> = ast.surface.groups.iter().collect();
    groups.sort_by(|a, b| a.0.cmp(b.0));
    for (name, row) in groups {
        let mut r = String::new();
        dump_row(ast, &mut r, row);
        let _ = writeln!(s, "capability {name} ={};", &r[2..]);
    }
    if !open_lib.is_empty() {
        s.push_str("}\n");
    }
}

fn append_doc(s: &mut String, head: &str, text: &str) {
    if text.is_empty() {
        return;
    }
    s.push_str(head);
    s.push('\n');
    let mut pos = 0;
    while pos <= text.len() {
        let end = text[pos..].find('\n').map_or(text.len(), |i| pos + i);
        let mut line = &text[pos..end];
        if line.ends_with('\r') {
            line = &line[..line.len() - 1];
        }
        let trimmed = line.trim_start_matches([' ', '\t']);
        s.push_str("    ");
        s.push_str(trimmed);
        s.push('\n');
        pos = end + 1;
    }
}

pub fn dump_docs(ast: &Ast, s: &mut String) {
    let fields = |owner: &str, fs: &[Field], s: &mut String| {
        for f in fs {
            if !f.is_pad {
                append_doc(s, &format!("field {owner}.{}", f.name), &f.doc);
            }
        }
    };
    for &d in &ast.topdecls {
        match &ast.nodes[d].kind {
            NodeKind::FnDecl(fn_id) => append_doc(
                s,
                &format!("fn {}", ast.functions[*fn_id].qname),
                &ast.functions[*fn_id].doc,
            ),
            NodeKind::StructDecl(st_id) => {
                let st = &ast.structs[*st_id];
                append_doc(s, &format!("struct {}", st.qname), &st.doc);
                fields(&st.qname, &st.fields, s);
            }
            NodeKind::EnumDecl(en_id) => {
                let en = &ast.enums[*en_id];
                append_doc(s, &format!("enum {}", en.qname), &en.doc);
                for v in &en.variants {
                    let name = format!("{}.{}", en.qname, v.name);
                    append_doc(s, &format!("variant {name}"), &v.doc);
                    fields(&name, &v.fields, s);
                }
            }
            NodeKind::AliasDecl(al_id) => append_doc(
                s,
                &format!("type {}", ast.aliases[*al_id].qname),
                &ast.aliases[*al_id].doc,
            ),
            NodeKind::VarDecl {
                is_const,
                is_var,
                ns,
                names,
                doc,
                ..
            } => {
                let kw = if *is_const {
                    "const "
                } else if *is_var {
                    "var "
                } else {
                    "let "
                };
                let qname = Ast::qualified_name(ns, names.first().map_or("", String::as_str));
                append_doc(s, &format!("{kw}{qname}"), doc);
            }
            _ => {}
        }
    }
}
