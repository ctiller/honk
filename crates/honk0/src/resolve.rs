use std::collections::{HashMap, HashSet};

use crate::ast::{AliasId, Ast, EnumId, GenericParam, NamespaceTable, StructId, TypeId, TypeKind};
use crate::diag::{Diagnostic, Line};

pub fn split_name<'a>(name: &'a str, usens: &'a str) -> (&'a str, &'a str, bool) {
    if let Some(rest) = name.strip_prefix("::") {
        (rest, "", true)
    } else if let Some(pos) = name.rfind("::") {
        (&name[pos + 2..], &name[..pos], true)
    } else {
        (name, usens, false)
    }
}

pub fn lookup_type_table<'a>(
    ast: &'a Ast,
    leaf: &str,
    ns: &str,
    qualified: bool,
) -> Option<&'a NamespaceTable> {
    let mut table = ast.find_ns(ns);
    if (!table.is_some_and(|t| t.type_name_exists(leaf))) && !qualified && !ns.is_empty() {
        table = ast.find_ns("");
    }
    table
}

pub fn lookup_struct_qualified(
    ast: &Ast,
    leaf: &str,
    ns: &str,
    qualified: bool,
) -> Option<StructId> {
    let table = lookup_type_table(ast, leaf, ns, qualified)?;
    table.struct_map.get(leaf).copied()
}

pub fn lookup_enum_qualified(ast: &Ast, leaf: &str, ns: &str, qualified: bool) -> Option<EnumId> {
    let table = lookup_type_table(ast, leaf, ns, qualified)?;
    table.enum_map.get(leaf).copied()
}

pub fn lookup_alias_qualified(ast: &Ast, leaf: &str, ns: &str, qualified: bool) -> Option<AliasId> {
    let table = lookup_type_table(ast, leaf, ns, qualified)?;
    table.alias_map.get(leaf).copied()
}

pub fn lookup_struct(ast: &Ast, name: &str, ns: &str) -> Option<StructId> {
    let (leaf, q_ns, qualified) = split_name(name, ns);
    lookup_struct_qualified(ast, leaf, q_ns, qualified)
}

pub fn lookup_enum(ast: &Ast, name: &str, ns: &str) -> Option<EnumId> {
    let (leaf, q_ns, qualified) = split_name(name, ns);
    lookup_enum_qualified(ast, leaf, q_ns, qualified)
}

pub fn lookup_alias(ast: &Ast, name: &str, ns: &str) -> Option<AliasId> {
    let (leaf, q_ns, qualified) = split_name(name, ns);
    lookup_alias_qualified(ast, leaf, q_ns, qualified)
}

fn get_written_qualified(ast: &Ast, line: Line) -> Option<String> {
    if line.file_idx >= ast.sources.len() || line.line == 0 || line.col == 0 {
        return None;
    }
    let content = &ast.sources[line.file_idx].1;
    let line_str = content.lines().nth(line.line - 1)?;
    let col0 = line.col - 1;
    if col0 >= line_str.len() {
        return None;
    }
    let bytes = &line_str.as_bytes()[col0..];
    let mut i = 0;
    let mut has_colon_colon = false;
    if i + 1 < bytes.len() && bytes[i] == b':' && bytes[i + 1] == b':' {
        has_colon_colon = true;
        i += 2;
    }
    loop {
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i == start && !has_colon_colon {
            break;
        }
        let mut j = i;
        while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
            j += 1;
        }
        if j + 1 < bytes.len() && bytes[j] == b':' && bytes[j + 1] == b':' {
            has_colon_colon = true;
            j += 2;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            i = j;
        } else {
            break;
        }
    }
    if has_colon_colon {
        let text = std::str::from_utf8(&bytes[..i]).ok()?;
        let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        Some(clean)
    } else {
        None
    }
}

fn add_error(errors: &mut Vec<Diagnostic>, line: Line, written: &str, msg: String) {
    let col = line.col;
    let end_col = if col > 0 && !written.is_empty() {
        col + written.len()
    } else {
        col.saturating_add(1)
    };
    errors.push(Diagnostic {
        file_idx: line.file_idx,
        line: line.line,
        col,
        end_line: line.line,
        end_col,
        message: msg,
        span: None,
    });
}

fn check_unknownin(
    ast: &Ast,
    tid: TypeId,
    generics: Option<&[GenericParam]>,
    errors: &mut Vec<Diagnostic>,
    seen: &mut HashSet<TypeId>,
    depth: usize,
) {
    if depth > 200 || !seen.insert(tid) {
        return;
    }
    match &ast.types[tid].kind {
        TypeKind::Generic { name, args, .. } => {
            for arg in args {
                check_unknownin(ast, *arg, generics, errors, seen, depth + 1);
            }
            if let Some(gens) = generics
                && gens.iter().any(|g| g.name == *name)
            {
                return;
            }
            add_error(
                errors,
                ast.types[tid].line,
                name,
                format!("unknown type: {}", name),
            );
        }
        TypeKind::Unresolved { args, .. } => {
            for arg in args {
                check_unknownin(ast, *arg, generics, errors, seen, depth + 1);
            }
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            check_unknownin(ast, *sub, generics, errors, seen, depth + 1);
        }
        TypeKind::Variant { adt, .. } => {
            check_unknownin(ast, *adt, generics, errors, seen, depth + 1);
        }
        TypeKind::Fn { args, rets, .. } => {
            for a in args {
                check_unknownin(ast, *a, generics, errors, seen, depth + 1);
            }
            for r in rets {
                check_unknownin(ast, *r, generics, errors, seen, depth + 1);
            }
        }
        TypeKind::Refined { base, .. } => {
            check_unknownin(ast, *base, generics, errors, seen, depth + 1);
        }
        _ => {}
    }
}

fn check_alias_cycles(
    ast: &Ast,
    tid: TypeId,
    state: &mut HashMap<AliasId, u8>,
    errors: &mut Vec<Diagnostic>,
    cycle_reported: &mut HashSet<TypeId>,
    depth: usize,
) {
    if depth > 500 {
        return;
    }
    match &ast.types[tid].kind {
        TypeKind::Unresolved { name, ns, args, .. } => {
            if let Some(aid) = lookup_alias(ast, name, ns) {
                if state.get(&aid) == Some(&1) {
                    if cycle_reported.insert(tid) {
                        add_error(
                            errors,
                            ast.types[tid].line,
                            name,
                            format!("type alias cycle involving: {}", name),
                        );
                    }
                    return;
                }
                if state.get(&aid) == Some(&2) {
                    return;
                }
                state.insert(aid, 1);
                let target_ty = ast.aliases[aid].ty;
                check_alias_cycles(ast, target_ty, state, errors, cycle_reported, depth + 1);
                state.insert(aid, 2);
            }
            for a in args {
                check_alias_cycles(ast, *a, state, errors, cycle_reported, depth + 1);
            }
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            check_alias_cycles(ast, *sub, state, errors, cycle_reported, depth + 1);
        }
        TypeKind::Variant { adt, .. } => {
            check_alias_cycles(ast, *adt, state, errors, cycle_reported, depth + 1);
        }
        TypeKind::Fn { args, rets, .. } => {
            for a in args {
                check_alias_cycles(ast, *a, state, errors, cycle_reported, depth + 1);
            }
            for r in rets {
                check_alias_cycles(ast, *r, state, errors, cycle_reported, depth + 1);
            }
        }
        TypeKind::Refined { base, .. } => {
            check_alias_cycles(ast, *base, state, errors, cycle_reported, depth + 1);
        }
        _ => {}
    }
}

pub fn resolve_type_names(ast: &mut Ast) {
    let mut errors: Vec<Diagnostic> = Vec::new();

    for tid in 0..ast.types.len() {
        let (leaf, q_ns, qualified, written_name) = match ast.types[tid].kind {
            TypeKind::Unresolved {
                ref name, ref ns, ..
            } => {
                if let Some(w) = get_written_qualified(ast, ast.types[tid].line) {
                    let (l, q, _) = split_name(&w, "");
                    (l.to_string(), q.to_string(), true, w)
                } else {
                    let (l, q, qual) = split_name(name, ns);
                    let w = if qual {
                        if q.is_empty() {
                            format!("::{}", l)
                        } else {
                            format!("{}::{}", q, l)
                        }
                    } else {
                        l.to_string()
                    };
                    (l.to_string(), q.to_string(), qual, w)
                }
            }
            _ => continue,
        };

        let varmode = match ast.types[tid].kind {
            TypeKind::Unresolved { varmode, .. } => varmode,
            _ => false,
        };

        if let Some(_sid) = lookup_struct_qualified(ast, &leaf, &q_ns, qualified) {
            if varmode {
                add_error(
                    &mut errors,
                    ast.types[tid].line,
                    &leaf,
                    format!("struct {} has no variable mode (.. applies to enums)", leaf),
                );
            }
        } else if let Some(_eid) = lookup_enum_qualified(ast, &leaf, &q_ns, qualified) {
            // Valid enum
        } else if let Some(_aid) = lookup_alias_qualified(ast, &leaf, &q_ns, qualified) {
            // Valid alias use
        } else if qualified {
            add_error(
                &mut errors,
                ast.types[tid].line,
                &written_name,
                format!("unknown type: {}", written_name),
            );
        } else if let TypeKind::Unresolved { args, .. } = &mut ast.types[tid].kind {
            let args = std::mem::take(args);
            ast.types[tid].kind = TypeKind::Generic {
                name: leaf,
                ns: q_ns,
                args,
                varmode,
            };
        }
    }

    let mut unknownin_seen = HashSet::new();
    for st in &ast.structs {
        for f in &st.fields {
            if let Some(ty) = f.ty {
                check_unknownin(
                    ast,
                    ty,
                    Some(&st.generics),
                    &mut errors,
                    &mut unknownin_seen,
                    0,
                );
            }
        }
    }
    for en in &ast.enums {
        for v in &en.variants {
            for f in &v.fields {
                if let Some(ty) = f.ty {
                    check_unknownin(
                        ast,
                        ty,
                        Some(&en.generics),
                        &mut errors,
                        &mut unknownin_seen,
                        0,
                    );
                }
            }
        }
    }
    for a in &ast.aliases {
        check_unknownin(ast, a.ty, None, &mut errors, &mut unknownin_seen, 0);
    }

    let mut alias_state: HashMap<AliasId, u8> = HashMap::new();
    let mut cycle_reported: HashSet<TypeId> = HashSet::new();
    for a in 0..ast.aliases.len() {
        check_alias_cycles(
            ast,
            ast.aliases[a].ty,
            &mut alias_state,
            &mut errors,
            &mut cycle_reported,
            0,
        );
    }

    for tid in 0..ast.types.len() {
        let (name, ns, args, varmode) = match &ast.types[tid].kind {
            TypeKind::Unresolved {
                name,
                ns,
                args,
                varmode,
            } => (name.clone(), ns.clone(), args.clone(), *varmode),
            _ => continue,
        };
        let Some(aid) = lookup_alias(ast, &name, &ns) else {
            continue;
        };

        if !args.is_empty() {
            add_error(
                &mut errors,
                ast.types[tid].line,
                &name,
                format!("type alias {} takes no type arguments", name),
            );
        }

        let mut target_tid = ast.aliases[aid].ty;
        let mut depth = 0;
        while depth <= ast.aliases.len() {
            if let TypeKind::Unresolved {
                name: ref tn,
                ns: ref tns,
                ..
            } = ast.types[target_tid].kind
                && let Some(next_aid) = lookup_alias(ast, tn, tns)
            {
                target_tid = ast.aliases[next_aid].ty;
                depth += 1;
                continue;
            }
            break;
        }

        let target_kind = ast.types[target_tid].kind.clone();
        let target_cq = ast.types[target_tid].cq;
        let target_tracked = ast.types[target_tid].tracked;

        if varmode {
            let is_enum = match &target_kind {
                TypeKind::Unresolved {
                    name: tn, ns: tns, ..
                } => lookup_enum(ast, tn, tns).is_some(),
                _ => false,
            };
            if is_enum {
                if matches!(&target_kind, TypeKind::Unresolved { varmode: true, .. }) {
                    add_error(
                        &mut errors,
                        ast.types[tid].line,
                        "",
                        "type is already variable-mode".to_string(),
                    );
                }
                let mut new_kind = target_kind;
                if let TypeKind::Unresolved {
                    ref mut varmode, ..
                } = new_kind
                {
                    *varmode = true;
                }
                ast.types[tid].kind = new_kind;
            } else {
                add_error(
                    &mut errors,
                    ast.types[tid].line,
                    "",
                    "variable mode (..) requires an ADT type".to_string(),
                );
                ast.types[tid].kind = target_kind;
            }
        } else {
            ast.types[tid].kind = target_kind;
        }
        ast.types[tid].cq = ast.types[tid].cq || target_cq;
        ast.types[tid].tracked = ast.types[tid].tracked || target_tracked;
    }

    for tid in 0..ast.types.len() {
        let (adt, name) = match &ast.types[tid].kind {
            TypeKind::Variant { adt, name } => (*adt, name.clone()),
            _ => continue,
        };
        if let TypeKind::Unresolved {
            name: ref en_name,
            ns: ref en_ns,
            ..
        } = ast.types[adt].kind
            && let Some(en_id) = lookup_enum(ast, en_name, en_ns)
        {
            let en = &ast.enums[en_id];
            if !en.variants.iter().any(|v| v.name == name) && !en.broken {
                add_error(
                    &mut errors,
                    ast.types[tid].line,
                    &name,
                    format!("enum {} has no variant named {}", en.name, name),
                );
            }
        }
    }

    let mut seen_diag = HashSet::new();
    errors.retain(|d| seen_diag.insert((d.file_idx, d.line, d.col, d.message.clone())));
    errors.sort_by_key(|a| (a.file_idx, a.line, a.col));
    for d in errors {
        ast.report(d);
    }
}
