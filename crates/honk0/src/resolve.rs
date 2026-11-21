use std::collections::{HashMap, HashSet};

pub use crate::ast::split_name;
use crate::ast::{
    AliasId, Ast, EnumId, GenericParam, NamespaceTable, NsKind, SStruct, StructId, TypeId, TypeKind,
};
use crate::diag::{Diagnostic, Line};

/// The table holding the innermost namespace-level declaration of `leaf`
/// (language §11.1), seen from the standard library's own code when `std`.
pub fn lookup_type_table<'a>(
    ast: &'a Ast,
    leaf: &str,
    ns: &str,
    qualified: bool,
    std: bool,
) -> Option<&'a NamespaceTable> {
    let name = if qualified {
        format!(
            "::{}",
            Ast::qualified_name(ns, leaf).trim_start_matches("::")
        )
    } else {
        leaf.to_string()
    };
    let usens = if qualified { "" } else { ns };
    ast.lookup_kind(&name, usens, std).map(|(_, t)| t)
}

pub fn lookup_struct_qualified(a: &Ast, l: &str, ns: &str, q: bool, std: bool) -> Option<StructId> {
    lookup_type_table(a, l, ns, q, std)?
        .struct_map
        .get(l)
        .copied()
}

pub fn lookup_enum_qualified(a: &Ast, l: &str, ns: &str, q: bool, std: bool) -> Option<EnumId> {
    lookup_type_table(a, l, ns, q, std)?
        .enum_map
        .get(l)
        .copied()
}

pub fn lookup_alias_qualified(a: &Ast, l: &str, ns: &str, q: bool, std: bool) -> Option<AliasId> {
    lookup_type_table(a, l, ns, q, std)?
        .alias_map
        .get(l)
        .copied()
}

pub fn lookup_alias(ast: &Ast, name: &str, ns: &str, std: bool) -> Option<AliasId> {
    let (l, q, qual) = split_name(name, ns);
    lookup_alias_qualified(ast, l, q, qual, std)
}

/// Alias `aid`'s target, its generics replaced by `args` (a generic alias
/// over plain types is transparent too, language §3.2).
fn alias_target(ast: &mut Ast, aid: AliasId, args: &[TypeId]) -> TypeId {
    let al = &ast.aliases[aid];
    let ty = al.ty;
    if al.generics.is_empty() {
        return ty;
    }
    let map: Vec<(String, TypeId)> = al
        .generics
        .iter()
        .map(|g| g.name.clone())
        .zip(args.iter().copied())
        .collect();
    crate::resolve_alias::subst_generics(ast, ty, &map)
}

/// A use of a block-local declaration that writes only the declaration's
/// own type arguments (all of them, or none for a literal to infer) also
/// supplies the enclosing functions' parameters it takes on, each meaning
/// what the enclosing instance binds (language §3.2).
fn with_captured_args(
    ast: &mut Ast,
    generics: &[GenericParam],
    mut args: Vec<TypeId>,
    line: crate::diag::Line,
) -> Vec<TypeId> {
    let own = generics.iter().filter(|g| !g.captured).count();
    if own == generics.len() || args.len() != own {
        return args;
    }
    for g in generics.iter().filter(|g| g.captured) {
        let t = ast.new_type(
            TypeKind::Generic {
                name: g.name.clone(),
                ns: String::new(),
                args: Vec::new(),
                varmode: false,
                expansion_binding: 0,
                expansion_error: String::new(),
            },
            line,
        );
        args.push(t);
    }
    args
}

/// Whether type `t` (a generic's bound) names a capability.
pub fn names_capability(ast: &Ast, t: TypeId) -> bool {
    let (TypeKind::Unresolved { name, ns, .. } | TypeKind::Generic { name, ns, .. }) =
        &ast.types[t].kind
    else {
        return false;
    };
    let (l, q, qual) = split_name(name, ns);
    lookup_type_table(ast, l, q, qual, ast.std_at(ast.types[t].line))
        .is_some_and(|t| t.effect_map.contains_key(l))
}

/// Whether the type name written at `line` is qualified (`::Q`, `a::Q`).
pub fn written_qualified(ast: &Ast, line: Line) -> bool {
    get_written_qualified(ast, line).is_some()
}

/// The qualified type name written at `line` (`::Q`, `a::Q`), if any.
pub fn get_written_qualified(ast: &Ast, line: Line) -> Option<String> {
    if line.file_idx >= ast.sources.len() || line.line == 0 || line.col == 0 {
        return None;
    }
    let content = &ast.sources[line.file_idx].1;
    let line_str = content.lines().nth(line.line - 1)?;
    let col0 = crate::diag::byte_of_col(line_str, line.col)?;
    let bytes = line_str.as_bytes().get(col0..)?;
    let mut i = 0;
    let mut has_colon_colon = false;
    if bytes.starts_with(b"::") {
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
        if bytes.get(j..)?.starts_with(b"::") {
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
        let text = std::str::from_utf8(bytes.get(..i)?).ok()?;
        Some(text.chars().filter(|c| !c.is_whitespace()).collect())
    } else {
        None
    }
}

struct Resolver<'a> {
    ast: &'a mut Ast,
    errors: Vec<Diagnostic>,
    reported: HashSet<usize>,
    unknowns: HashMap<usize, StructId>,
}

impl<'a> Resolver<'a> {
    fn error(&mut self, detail_id: usize, line: Line, written: &str, msg: String) {
        if !self.reported.insert(detail_id) {
            return;
        }
        let end_col = if line.col > 0 && !written.is_empty() {
            line.col + written.chars().count()
        } else {
            line.col.saturating_add(1)
        };
        self.errors.push(Diagnostic {
            file_idx: line.file_idx,
            line: line.line,
            col: line.col,
            end_line: line.line,
            end_col,
            message: msg,
            ..Default::default()
        });
    }

    fn make_unknown(&mut self, tid: TypeId, name: &str) {
        let (did, line) = (self.ast.types[tid].detail_id, self.ast.types[tid].line);
        let sid = *self.unknowns.entry(did).or_insert_with(|| {
            let sid = self.ast.structs.len();
            self.ast.structs.push(SStruct {
                name: name.to_string(),
                ns: String::new(),
                qname: name.to_string(),
                is_root: false,
                is_tracked: false,
                is_open: false,
                generics: Vec::new(),
                fields: Vec::new(),
                invariants: Vec::new(),
                discharge_req: None,
                broken: true,
                unknown: true,
                insts: Vec::new(),
                line,
                name_at: line,
                end: line,
                doc: String::new(),
            });
            sid
        });
        self.ast.types[tid].kind = TypeKind::Struct {
            st: sid,
            args: Vec::new(),
            inst: None,
        };
    }

    fn check_unknownin(
        &mut self,
        tid: TypeId,
        generics: Option<&[GenericParam]>,
        seen: &mut HashSet<TypeId>,
        depth: usize,
    ) {
        if depth > 200 || !seen.insert(tid) {
            return;
        }
        match self.ast.types[tid].kind.clone() {
            TypeKind::Generic {
                name,
                ns,
                args,
                expansion_binding,
                ..
            } => {
                for a in args {
                    self.check_unknownin(a, generics, seen, depth + 1);
                }
                if expansion_binding != 0
                    || generics.is_some_and(|g| g.iter().any(|p| p.name == name))
                    || crate::spec_types::spec_type(self.ast, tid).is_some()
                {
                    return;
                }
                let (did, l) = (self.ast.types[tid].detail_id, self.ast.types[tid].line);
                // A name means its innermost declaration (§11.1).
                let msg = match self.ast.lookup_kind(&name, &ns, self.ast.std_at(l)) {
                    Some((k @ (NsKind::Global(_) | NsKind::Fns), _)) => {
                        format!("{name} is a {}, not a type", k.what())
                    }
                    _ => format!("unknown type: {}", name),
                };
                self.error(did, l, &name, msg);
                self.make_unknown(tid, &name);
            }
            TypeKind::Array { sub, .. }
            | TypeKind::Slice { sub }
            | TypeKind::Ref { sub, .. }
            | TypeKind::Variant { adt: sub, .. }
            | TypeKind::Refined { base: sub, .. } => {
                self.check_unknownin(sub, generics, seen, depth + 1);
            }
            TypeKind::Struct { args, .. }
            | TypeKind::Enum { args, .. }
            | TypeKind::Unresolved { args, .. } => {
                for a in args {
                    self.check_unknownin(a, generics, seen, depth + 1);
                }
            }
            TypeKind::Fn { args, rets, .. } => {
                for a in args.into_iter().chain(rets) {
                    self.check_unknownin(a, generics, seen, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn check_alias_cycles(&mut self, tid: TypeId, state: &mut HashMap<AliasId, u8>, depth: usize) {
        if depth > 500 {
            return;
        }
        match self.ast.types[tid].kind.clone() {
            TypeKind::Unresolved { name, ns, args, .. } => {
                let std = self.ast.std_at(self.ast.types[tid].line);
                if let Some(aid) = lookup_alias(self.ast, &name, &ns, std) {
                    if state.get(&aid) == Some(&1) {
                        let (did, l) = (self.ast.types[tid].detail_id, self.ast.types[tid].line);
                        self.error(
                            did,
                            l,
                            &name,
                            format!("type alias cycle involving: {}", name),
                        );
                        self.make_unknown(tid, &name);
                        return;
                    }
                    if state.get(&aid) == Some(&2) {
                        return;
                    }
                    state.insert(aid, 1);
                    let target_ty = self.ast.aliases[aid].ty;
                    self.check_alias_cycles(target_ty, state, depth + 1);
                    state.insert(aid, 2);
                }
                for a in args {
                    self.check_alias_cycles(a, state, depth + 1);
                }
            }
            TypeKind::Array { sub, .. }
            | TypeKind::Slice { sub }
            | TypeKind::Ref { sub, .. }
            | TypeKind::Variant { adt: sub, .. }
            | TypeKind::Refined { base: sub, .. } => {
                self.check_alias_cycles(sub, state, depth + 1);
            }
            TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
                for a in args {
                    self.check_alias_cycles(a, state, depth + 1);
                }
            }
            TypeKind::Fn { args, rets, .. } => {
                for a in args.into_iter().chain(rets) {
                    self.check_alias_cycles(a, state, depth + 1);
                }
            }
            _ => {}
        }
    }
}

pub fn resolve_type_names(ast: &mut Ast) {
    crate::expansion_bind::bind_expansion_names(ast);
    crate::ast::programs::lower_program_types(ast);

    let mut r = Resolver {
        ast,
        errors: Vec::new(),
        reported: HashSet::new(),
        unknowns: HashMap::new(),
    };

    for tid in 0..r.ast.types.len() {
        let (leaf, q_ns, qualified, written_name) = match r.ast.types[tid].kind {
            TypeKind::Unresolved {
                ref name, ref ns, ..
            } => {
                // The source's spelling, unless this type was renamed since
                // (an instance's specialization).
                if let Some(w) = get_written_qualified(r.ast, r.ast.types[tid].line)
                    .filter(|w| split_name(w, "").0 == split_name(name, ns).0)
                {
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

        let (varmode, args, exp_bind, exp_err) = match &mut r.ast.types[tid].kind {
            TypeKind::Unresolved {
                varmode,
                args,
                expansion_binding,
                expansion_error,
                ..
            } => (
                *varmode,
                std::mem::take(args),
                *expansion_binding,
                std::mem::take(expansion_error),
            ),
            _ => continue,
        };

        let (did, line) = (r.ast.types[tid].detail_id, r.ast.types[tid].line);
        let std = r.ast.std_at(line);

        if let Some(sid) = lookup_struct_qualified(r.ast, &leaf, &q_ns, qualified, std) {
            if varmode {
                let msg = format!("struct {} has no variable mode (.. applies to enums)", leaf);
                r.error(did, line, &leaf, msg);
            }
            let generics = r.ast.structs[sid].generics.clone();
            let args = with_captured_args(r.ast, &generics, args, line);
            r.ast.types[tid].kind = TypeKind::Struct {
                st: sid,
                args,
                inst: None,
            };
        } else if let Some(eid) = lookup_enum_qualified(r.ast, &leaf, &q_ns, qualified, std) {
            let generics = r.ast.enums[eid].generics.clone();
            let args = with_captured_args(r.ast, &generics, args, line);
            r.ast.types[tid].kind = TypeKind::Enum {
                en: eid,
                args,
                varmode,
                inst: None,
            };
        } else if let Some(aid) = lookup_alias_qualified(r.ast, &leaf, &q_ns, qualified, std) {
            let generics = r.ast.aliases[aid].generics.clone();
            let args = with_captured_args(r.ast, &generics, args, line);
            if let TypeKind::Unresolved {
                args: ref mut a,
                expansion_error: ref mut e,
                ..
            } = r.ast.types[tid].kind
            {
                *a = args;
                *e = exp_err;
            }
        } else if qualified
            && r.ast.surface.call_tyargs.contains(&tid)
            && r.ast
                .find_ns(&q_ns)
                .is_some_and(|t| t.function_map.contains_key(&leaf))
        {
            // A call's explicit argument may name a function (§7.6): the
            // callee's parameter decides, when the call is checked.
            r.ast.types[tid].kind = TypeKind::Generic {
                name: written_name,
                ns: String::new(),
                args,
                varmode,
                expansion_binding: exp_bind,
                expansion_error: exp_err,
            };
        } else if qualified
            && !r
                .ast
                .find_ns(&q_ns)
                .is_some_and(|t| t.effect_map.contains_key(&leaf))
        {
            // A capability names a generic's bound (effects §3.7), not a type.
            r.error(
                did,
                line,
                &written_name,
                format!("unknown type: {}", written_name),
            );
            r.make_unknown(tid, &written_name);
        } else {
            r.ast.types[tid].kind = TypeKind::Generic {
                name: leaf,
                ns: q_ns,
                args,
                varmode,
                expansion_binding: exp_bind,
                expansion_error: exp_err,
            };
        }
    }

    let mut unknownin_seen = HashSet::new();
    for sid in 0..r.ast.structs.len() {
        let st = &r.ast.structs[sid];
        let (gens, tys) = (
            st.generics.clone(),
            st.fields.iter().filter_map(|f| f.ty).collect::<Vec<_>>(),
        );
        for ty in tys {
            r.check_unknownin(ty, Some(&gens), &mut unknownin_seen, 0);
        }
    }
    for eid in 0..r.ast.enums.len() {
        let en = &r.ast.enums[eid];
        let (gens, tys) = (
            en.generics.clone(),
            en.variants
                .iter()
                .flat_map(|v| v.fields.iter().filter_map(|f| f.ty))
                .collect::<Vec<_>>(),
        );
        for ty in tys {
            r.check_unknownin(ty, Some(&gens), &mut unknownin_seen, 0);
        }
    }
    // (An alias's instance generics, bound by a capability, may be named in
    // its target, as effects §3.7's instances are: it is specialized per
    // instance before typechecking.)
    for aid in 0..r.ast.aliases.len() {
        let ty = r.ast.aliases[aid].ty;
        let gens: Vec<GenericParam> = (r.ast.aliases[aid].generics.iter())
            .filter(|g| {
                g.bound.is_some_and(|b| names_capability(r.ast, b))
                    || crate::resolve_alias::plain_generics(r.ast, aid)
            })
            .cloned()
            .collect();
        r.check_unknownin(ty, Some(&gens), &mut unknownin_seen, 0);
    }

    let mut alias_state: HashMap<AliasId, u8> = HashMap::new();
    for aid in 0..r.ast.aliases.len() {
        r.check_alias_cycles(r.ast.aliases[aid].ty, &mut alias_state, 0);
    }

    // A worklist: a generic alias's use clones its target, whose own alias
    // uses are resolved in turn.
    let mut tid = 0;
    while tid < r.ast.types.len() {
        tid += 1;
        let tid = tid - 1;
        let (name, ns, args, varmode) = match &r.ast.types[tid].kind {
            TypeKind::Unresolved {
                name,
                ns,
                args,
                varmode,
                ..
            } => (name.clone(), ns.clone(), args.clone(), *varmode),
            _ => continue,
        };
        let std = r.ast.std_at(r.ast.types[tid].line);
        let Some(aid) = lookup_alias(r.ast, &name, &ns, std) else {
            continue;
        };
        let plain = crate::resolve_alias::plain_generics(r.ast, aid);
        // An instance's alias is specialized before typechecking.
        if !r.ast.aliases[aid].generics.is_empty() && !plain {
            continue;
        }

        let (did, line) = (r.ast.types[tid].detail_id, r.ast.types[tid].line);

        let want = r.ast.aliases[aid].generics.len();
        if args.len() != want {
            let msg = if want == 0 {
                format!("type alias {} takes no type arguments", name)
            } else {
                format!(
                    "type alias {name} takes {want} type argument{}, given {}",
                    if want == 1 { "" } else { "s" },
                    args.len()
                )
            };
            r.error(did, line, &name, msg);
            if want > 0 {
                r.make_unknown(tid, &name);
                continue;
            }
        }

        let mut target_tid = alias_target(r.ast, aid, &args);
        let mut depth = 0;
        while depth <= r.ast.aliases.len() {
            if let TypeKind::Unresolved {
                name: ref tn,
                ns: ref tns,
                args: ref targs,
                ..
            } = r.ast.types[target_tid].kind
                && let Some(next_aid) = lookup_alias(r.ast, tn, tns, std)
                && (r.ast.aliases[next_aid].generics.is_empty()
                    || crate::resolve_alias::plain_generics(r.ast, next_aid)
                        && targs.len() == r.ast.aliases[next_aid].generics.len())
            {
                let targs = targs.clone();
                target_tid = alias_target(r.ast, next_aid, &targs);
                depth += 1;
                continue;
            }
            break;
        }

        let mut varmode = varmode;
        let target_kind = r.ast.types[target_tid].kind.clone();
        if varmode {
            match &target_kind {
                TypeKind::Enum {
                    varmode: target_varmode,
                    ..
                } => {
                    if *target_varmode {
                        r.error(did, line, "", "type is already variable-mode".to_string());
                        varmode = false;
                    }
                }
                TypeKind::Struct { st, .. } if r.ast.structs[*st].unknown => {
                    varmode = false;
                }
                _ => {
                    r.error(
                        did,
                        line,
                        "",
                        "variable mode (..) requires an ADT type".to_string(),
                    );
                    varmode = false;
                }
            }
        }

        if varmode {
            if let TypeKind::Enum { en, args, .. } = &target_kind {
                r.ast.types[tid].kind = TypeKind::Enum {
                    en: *en,
                    args: args.clone(),
                    varmode: true,
                    inst: None,
                };
            }
        } else {
            r.ast.types[tid].kind = target_kind;
        }

        let (tcq, ttrk, tix) = (
            r.ast.types[target_tid].cq,
            r.ast.types[target_tid].tracked,
            r.ast.types[target_tid].ix.clone(),
        );
        let t = &mut r.ast.types[tid];
        t.cq |= tcq;
        t.tracked |= ttrk;
        if t.ix.is_none() {
            t.ix = tix;
        }
        t.alias_use = true;
    }

    for tid in 0..r.ast.types.len() {
        if let TypeKind::Refined { base, .. } = r.ast.types[tid].kind {
            let (bcq, btrk, bix) = (
                r.ast.types[base].cq,
                r.ast.types[base].tracked,
                r.ast.types[base].ix.clone(),
            );
            let t = &mut r.ast.types[tid];
            t.cq |= bcq;
            t.tracked |= btrk;
            if t.ix.is_none() {
                t.ix = bix;
            }
        }
    }

    // `const` alone qualifies the first reference or slice built on the
    // base type (§2.4): `A&` for `type A = const C;` is `const C&`.
    for tid in 0..r.ast.types.len() {
        let (TypeKind::Ref { sub, .. } | TypeKind::Slice { sub }) = r.ast.types[tid].kind else {
            continue;
        };
        let st = &r.ast.types[sub];
        if st.alias_use && st.cq && !crate::ast::types::is_ref_or_slice(st) {
            let plain = r.ast.plain_of(sub);
            r.ast.types[tid].cq = true;
            match &mut r.ast.types[tid].kind {
                TypeKind::Ref { sub, .. } | TypeKind::Slice { sub } => *sub = plain,
                _ => {}
            }
        }
    }

    for tid in 0..r.ast.types.len() {
        let (adt, name) = match &r.ast.types[tid].kind {
            TypeKind::Variant { adt, name, .. } => (*adt, name.clone()),
            _ => continue,
        };
        let (did, line) = (r.ast.types[tid].detail_id, r.ast.types[tid].line);

        match &r.ast.types[adt].kind {
            TypeKind::Struct { st, .. } if r.ast.structs[*st].unknown => {
                let dummy_name = format!("{}.{}", r.ast.structs[*st].name, name);
                r.make_unknown(tid, &dummy_name);
            }
            TypeKind::Enum { en, .. } => {
                let eid = *en;
                if let Some(v_idx) = r.ast.enums[eid].find_variant(&name) {
                    if let TypeKind::Variant {
                        ref mut variant, ..
                    } = r.ast.types[tid].kind
                    {
                        *variant = Some(v_idx);
                    }
                } else {
                    if !r.ast.enums[eid].broken {
                        let msg = format!(
                            "enum {} has no variant named {}",
                            r.ast.enums[eid].name, name
                        );
                        r.error(did, line, &name, msg);
                    }
                    let dummy_name = format!("{}.{}", r.ast.enums[eid].qname, name);
                    r.make_unknown(tid, &dummy_name);
                }
            }
            _ => {}
        }
    }

    let mut seen_diag = HashSet::new();
    r.errors
        .retain(|d| seen_diag.insert((d.file_idx, d.line, d.col, d.message.clone())));
    r.errors.sort_by_key(|a| (a.file_idx, a.line, a.col));
    for d in r.errors {
        r.ast.report(d);
    }
}
