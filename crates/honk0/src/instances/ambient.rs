//! Make ambient pool dependencies explicit before installation specialization.
use super::bound_capability;
use crate::ast::*;
use crate::clone::children;
use std::collections::{BTreeSet, HashSet};

type Caps = BTreeSet<EffectId>;

/// Ordinary grow-array results do not require an installation's global pool
/// identity. Create one only when an index, bound or relative type names it.
pub(super) fn pool_identity_needed(ast: &Ast, c: EffectId) -> bool {
    let generics = ast
        .functions
        .iter()
        .flat_map(|f| &f.generics)
        .chain(ast.structs.iter().flat_map(|s| &s.generics))
        .chain(ast.enums.iter().flat_map(|e| &e.generics))
        .chain(ast.aliases.iter().flat_map(|a| &a.generics));
    let bound_names: HashSet<&str> = generics
        .filter(|g| bound_capability(ast, g) == Some(c))
        .map(|g| g.name.as_str())
        .collect();
    let names_cap = |name: &str, ns: &str| {
        name.split_once('.').is_some_and(|(root, _)| {
            cap(ast, root, ns) == Some(c) || (ns.is_empty() && bound_names.contains(root))
        })
    };
    ast.types.iter().any(|t| {
        t.ix.as_ref().is_some_and(|ix| names_cap(&ix.name, &ix.ns))
            || matches!(&t.kind, TypeKind::Ref { pool_name, pool_ns, .. } if names_cap(pool_name, pool_ns))
    })
}

fn cap(ast: &Ast, name: &str, ns: &str) -> Option<EffectId> {
    let (leaf, ns, _) = split_name(name, ns);
    ast.find_ns(ns)?.effect_map.get(leaf).copied()
}

fn type_caps(ast: &Ast, t: TypeId, seen: &mut HashSet<TypeId>, out: &mut Caps) {
    if !seen.insert(t) {
        return;
    }
    let ty = &ast.types[t];
    if let Some(ix) = &ty.ix
        && let Some((name, _)) = ix.name.split_once('.')
    {
        out.extend(cap(ast, name, &ix.ns));
    }
    match &ty.kind {
        TypeKind::Ref {
            sub,
            pool_name,
            pool_ns,
            ..
        } => {
            if let Some((name, _)) = pool_name.split_once('.') {
                out.extend(cap(ast, name, pool_ns));
            }
            type_caps(ast, *sub, seen, out);
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => type_caps(ast, *sub, seen, out),
        TypeKind::Variant { adt, .. } => type_caps(ast, *adt, seen, out),
        TypeKind::Refined { base, .. } => type_caps(ast, *base, seen, out),
        TypeKind::Fn { args, rets, .. } => {
            for &t in args.iter().chain(rets) {
                type_caps(ast, t, seen, out);
            }
        }
        TypeKind::Struct { st, args, .. } => {
            for t in args
                .iter()
                .copied()
                .chain(ast.structs[*st].fields.iter().filter_map(|f| f.ty))
            {
                type_caps(ast, t, seen, out);
            }
        }
        TypeKind::Enum { en, args, .. } => {
            for t in args.iter().copied().chain(
                ast.enums[*en]
                    .variants
                    .iter()
                    .flat_map(|v| v.fields.iter().filter_map(|f| f.ty)),
            ) {
                type_caps(ast, t, seen, out);
            }
        }
        TypeKind::Unresolved { args, .. } | TypeKind::Generic { args, .. } => {
            for &t in args {
                type_caps(ast, t, seen, out);
            }
        }
        _ => {}
    }
}

fn node_caps(
    ast: &Ast,
    n: NodeId,
    handled: &Caps,
    needed: &Caps,
    fdeps: &[Caps],
    generics: &Caps,
    out: &mut Caps,
) {
    let mut own = Caps::new();
    let mut ts = Vec::new();
    match &ast.nodes[n].kind {
        NodeKind::WithExpr {
            handler_name,
            handler_args,
            body,
            inline_members,
            ..
        } => {
            for &a in handler_args {
                node_caps(ast, a, handled, needed, fdeps, generics, out);
            }
            let c = match crate::lower_effects::named_handler(ast, handler_name) {
                Some(h) => cap(ast, &ast.handlers[h].effect_name, &ast.handlers[h].ns),
                None => cap(ast, handler_name, ""),
            };
            let mut inner = handled.clone();
            inner.extend(c);
            node_caps(ast, *body, &inner, needed, fdeps, generics, out);
            for m in inline_members {
                node_caps(ast, m.body, handled, needed, fdeps, generics, out);
            }
            return;
        }
        NodeKind::Call { callee, tyargs, .. } => {
            ts.extend(tyargs);
            if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                let (leaf, ns, _) = split_name(name, ns);
                if let Some(fs) = ast.find_ns(ns).and_then(|s| s.function_map.get(leaf)) {
                    for &f in fs {
                        own.extend(fdeps[f].iter().copied());
                        for (i, g) in ast.functions[f].generics.iter().enumerate() {
                            let Some(bound) = bound_capability(ast, g) else {
                                continue;
                            };
                            if let Some(&t) = tyargs.get(i) {
                                match &ast.types[t].kind {
                                    TypeKind::Unresolved { name, ns, .. }
                                    | TypeKind::Generic { name, ns, .. } => {
                                        own.extend(cap(ast, name, ns));
                                    }
                                    _ => {}
                                }
                            } else if !generics.contains(&bound) {
                                own.insert(bound);
                            }
                        }
                    }
                }
            }
        }
        NodeKind::Ident { name, ns } => {
            let (_, prefix, qualified) = split_name(name, ns);
            if qualified {
                let scope = if name.starts_with("::") { "" } else { ns };
                own.extend(cap(ast, prefix, scope).filter(|c| needed.contains(c)));
            }
        }
        NodeKind::VarDecl { ty, .. } => ts.extend(ty),
        NodeKind::AsCast { ty, .. } | NodeKind::StructLit { ty, .. } => ts.push(ty),
        NodeKind::FunVal { params, .. } => ts.extend(params.iter().filter_map(|p| p.ty.as_ref())),
        NodeKind::ForLoop {
            var_type, idx_type, ..
        } => {
            ts.extend(var_type);
            ts.extend(idx_type);
        }
        NodeKind::FnDecl(f) => {
            let sf = &ast.functions[*f];
            for t in sf
                .params
                .iter()
                .filter_map(|p| p.ty)
                .chain(sf.rets.iter().copied())
            {
                type_caps(ast, t, &mut HashSet::new(), &mut own);
            }
            if let Some(b) = sf.body {
                node_caps(ast, b, handled, needed, fdeps, generics, &mut own);
            }
        }
        _ => {}
    }
    for &t in ts {
        type_caps(ast, t, &mut HashSet::new(), &mut own);
    }
    out.extend(own.difference(handled).copied());
    children(ast, n, |c| {
        node_caps(ast, c, handled, needed, fdeps, generics, out)
    });
}

fn generic(ast: &mut Ast, c: EffectId) -> GenericParam {
    let e = &ast.effects[c];
    let (name, ns, qname, line) = (e.name.clone(), e.ns.clone(), e.qname.clone(), e.line);
    let bound = ast.new_type(
        TypeKind::Unresolved {
            name,
            ns,
            args: Vec::new(),
            varmode: false,
            expansion_binding: 0,
            expansion_error: String::new(),
        },
        line,
    );
    GenericParam {
        name: qname,
        bound: Some(bound),
        default: None,
        line,
    }
}

pub(super) fn explicit_dependencies(ast: &mut Ast) {
    let mut needed = Caps::new();
    let mut seen = HashSet::new();
    for t in 0..ast.types.len() {
        type_caps(ast, t, &mut seen, &mut needed);
    }
    if needed.is_empty() {
        return;
    }
    let mut deps = vec![Caps::new(); ast.functions.len()];
    loop {
        let mut next = deps.clone();
        for (f, sf) in ast.functions.iter().enumerate() {
            if sf.is_nested {
                continue;
            }
            for t in sf
                .params
                .iter()
                .filter_map(|p| p.ty)
                .chain(sf.rets.iter().copied())
            {
                type_caps(ast, t, &mut HashSet::new(), &mut next[f]);
            }
            for t in sf.generics.iter().filter_map(|g| g.bound) {
                type_caps(ast, t, &mut HashSet::new(), &mut next[f]);
            }
            for e in &sf.effects {
                next[f].extend(cap(ast, &e.name, &e.ns).filter(|c| needed.contains(c)));
            }
            if let Some(b) = sf.body {
                let generics = sf
                    .generics
                    .iter()
                    .filter_map(|g| bound_capability(ast, g))
                    .collect();
                node_caps(
                    ast,
                    b,
                    &Caps::new(),
                    &needed,
                    &deps,
                    &generics,
                    &mut next[f],
                );
            }
        }
        if next == deps {
            break;
        }
        deps = next;
    }
    for (f, cs) in deps.iter().enumerate() {
        if cs.is_empty() {
            continue;
        }
        if cs.len() > 1
            || ast.functions[f]
                .generics
                .iter()
                .any(|g| bound_capability(ast, g).is_some())
        {
            let line = ast.functions[f].line;
            ast.report(crate::diag::Diagnostic::new(
                line.file_idx,
                line.line,
                line.col,
                "specialization over multiple ambient pool dependencies is not implemented",
            ));
            continue;
        }
        let g = generic(ast, *cs.first().unwrap());
        ast.functions[f].generics.push(g);
    }
    let declarations: Vec<super::Decl> = (0..ast.structs.len())
        .map(super::Decl::Struct)
        .chain((0..ast.enums.len()).map(super::Decl::Enum))
        .chain((0..ast.aliases.len()).map(super::Decl::Alias))
        .collect();
    for d in declarations {
        let (ts, gs, line): (Vec<TypeId>, _, _) = match d {
            super::Decl::Struct(s) => (
                ast.structs[s].fields.iter().filter_map(|f| f.ty).collect(),
                ast.structs[s].generics.clone(),
                ast.structs[s].line,
            ),
            super::Decl::Enum(e) => (
                ast.enums[e]
                    .variants
                    .iter()
                    .flat_map(|v| v.fields.iter().filter_map(|f| f.ty))
                    .collect(),
                ast.enums[e].generics.clone(),
                ast.enums[e].line,
            ),
            super::Decl::Alias(a) => (
                vec![ast.aliases[a].ty],
                ast.aliases[a].generics.clone(),
                ast.aliases[a].line,
            ),
            _ => unreachable!(),
        };
        let mut cs = Caps::new();
        for t in ts {
            type_caps(ast, t, &mut HashSet::new(), &mut cs);
        }
        if cs.is_empty() {
            continue;
        }
        if cs.len() > 1 || gs.iter().any(|g| bound_capability(ast, g).is_some()) {
            ast.report(crate::diag::Diagnostic::new(
                line.file_idx,
                line.line,
                line.col,
                "specialization over multiple ambient pool dependencies is not implemented",
            ));
            continue;
        }
        let g = generic(ast, *cs.first().unwrap());
        match d {
            super::Decl::Struct(s) => ast.structs[s].generics.push(g),
            super::Decl::Enum(e) => ast.enums[e].generics.push(g),
            super::Decl::Alias(a) => ast.aliases[a].generics.push(g),
            _ => unreachable!(),
        }
    }
}

pub(super) fn type_depends_on(ast: &Ast, t: TypeId, c: EffectId) -> bool {
    let mut caps = Caps::new();
    type_caps(ast, t, &mut HashSet::new(), &mut caps);
    caps.contains(&c)
}
