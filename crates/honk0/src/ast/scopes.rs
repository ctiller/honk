//! The namespace part of the one scoped name lookup (language §11.1): a name
//! means its innermost declaration, whatever its kind. The standard
//! library's declarations of a name the program also declares (not both
//! functions) move to a hidden table of their namespace, which only the
//! standard library's own code sees, before the program's.

use std::collections::HashMap;

use super::*;

/// What one namespace table declares by a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NsKind {
    Global(NodeId),
    Fns,
    Type,
    Capability,
    Handler,
    Namespace,
}

impl NsKind {
    /// The kind's name in diagnostics.
    pub fn what(self) -> &'static str {
        match self {
            NsKind::Global(_) => "variable",
            NsKind::Fns => "function",
            NsKind::Type => "type",
            NsKind::Capability => "capability",
            NsKind::Handler => "handler",
            NsKind::Namespace => "namespace",
        }
    }
}

/// The key of namespace `ns`'s hidden standard-library table.
pub fn hidden_key(ns: &str) -> String {
    format!("\u{0}{ns}")
}

/// The key of namespace `ns`'s table as namespace `std` holds it: the
/// prelude scope's declarations alone (§11.1).
pub fn std_key(ns: &str) -> String {
    format!("\u{1}{ns}")
}

/// The namespace a qualifier names inside `std` (`""` for `std::x`,
/// `"ascii"` for `std::ascii::x`), if `ns` starts with `std`.
pub fn std_inner(ns: &str) -> Option<&str> {
    if ns == "std" {
        return Some("");
    }
    ns.strip_prefix("std::")
}

impl NamespaceTable {
    pub fn kind_of(&self, leaf: &str) -> Option<NsKind> {
        if let Some(&g) = self.global_map.get(leaf) {
            return Some(NsKind::Global(g));
        }
        if self.function_map.get(leaf).is_some_and(|f| !f.is_empty()) {
            return Some(NsKind::Fns);
        }
        if self.type_name_exists(leaf) {
            return Some(NsKind::Type);
        }
        if self.effect_map.contains_key(leaf) {
            return Some(NsKind::Capability);
        }
        if self.handler_map.contains_key(leaf) {
            return Some(NsKind::Handler);
        }
        None
    }
}

impl Ast {
    /// The namespace tables `name`, used in namespace `usens`, is looked
    /// up in, innermost first, with its leaf; `std` when the use is the
    /// standard library's own code, which sees its hidden tables first.
    pub fn name_tables(&self, name: &str, usens: &str, std: bool) -> Vec<&NamespaceTable> {
        let (_, ns, qualified) = split_name(name, usens);
        if qualified
            && self.find_ns("std").is_none()
            && let Some(inner) = std_inner(ns)
        {
            return self.namespaces.get(&std_key(inner)).into_iter().collect();
        }
        let mut nss = vec![ns];
        if !qualified && !ns.is_empty() {
            nss.push("");
        }
        let mut out = Vec::new();
        for n in nss {
            if std && let Some(t) = self.namespaces.get(&hidden_key(n)) {
                out.push(t);
            }
            if let Some(t) = self.find_ns(n) {
                out.push(t);
            }
        }
        out
    }

    /// The innermost namespace-level declaration of `name` (§11.1), and
    /// the table holding it.
    pub fn lookup_kind(
        &self,
        name: &str,
        usens: &str,
        std: bool,
    ) -> Option<(NsKind, &NamespaceTable)> {
        let leaf = split_name(name, usens).0;
        for t in self.name_tables(name, usens, std) {
            if let Some(k) = t.kind_of(leaf) {
                return Some((k, t));
            }
        }
        let (_, ns, qualified) = split_name(name, usens);
        if !(qualified && !ns.is_empty())
            && !leaf.is_empty()
            && self.namespaces.contains_key(leaf)
            && let Some(t) = self.find_ns("")
        {
            return Some((NsKind::Namespace, t));
        }
        None
    }

    /// The overload set `name` means at namespace level, empty when its
    /// innermost declaration is not functions.
    pub fn lookup_functions_in(&self, name: &str, usens: &str, std: bool) -> &[FnId] {
        match self.lookup_kind(name, usens, std) {
            Some((NsKind::Fns, t)) => &t.function_map[split_name(name, usens).0],
            _ => &[],
        }
    }

    /// The global `name` means at namespace level, if its innermost
    /// declaration is one.
    pub fn lookup_global_in(&self, name: &str, usens: &str, std: bool) -> Option<NodeId> {
        match self.lookup_kind(name, usens, std) {
            Some((NsKind::Global(g), _)) => Some(g),
            _ => None,
        }
    }

    /// The table whose type `name` means, if its innermost declaration is
    /// a type.
    pub fn lookup_type_in<'a>(
        &'a self,
        name: &'a str,
        usens: &str,
        std: bool,
    ) -> Option<(&'a NamespaceTable, &'a str)> {
        match self.lookup_kind(name, usens, std) {
            Some((NsKind::Type, t)) => Some((t, name.rsplit_once("::").map_or(name, |p| p.1))),
            _ => None,
        }
    }

    /// Whether `t` is the global namespace's table, its hidden one, or
    /// `std`'s.
    pub fn is_global_table(&self, t: &NamespaceTable) -> bool {
        let same = |k: &str| self.namespaces.get(k).is_some_and(|g| std::ptr::eq(g, t));
        same("") || same(&hidden_key("")) || same(&std_key(""))
    }

    /// The qualifier of `name`, used in namespace `usens`, and what it
    /// means at namespace level when that is neither a namespace nor a
    /// capability (§11.1): `a` in `a::x` is looked up as any name.
    pub fn qualifier_blocked<'a>(
        &self,
        name: &'a str,
        usens: &str,
        std: bool,
    ) -> Option<(&'a str, NsKind)> {
        if name.starts_with("::") {
            return None;
        }
        let (q, _) = name.split_once("::")?;
        // The library's code sees its own declarations first: those in
        // its own namespace, then the global one, then its namespaces.
        let kind = if std {
            let mut keys = vec![std_key(usens)];
            if !usens.is_empty() {
                keys.push(std_key(""));
            }
            let own = keys
                .iter()
                .filter_map(|k| self.namespaces.get(k)?.kind_of(q))
                .next();
            match own {
                Some(k) => Some(k),
                None if self.namespaces.contains_key(&std_key(q)) => None,
                None => self.lookup_kind(q, usens, std).map(|p| p.0),
            }
        } else {
            self.lookup_kind(q, usens, std).map(|p| p.0)
        };
        match kind {
            Some(NsKind::Namespace | NsKind::Capability) | None => None,
            Some(k) => Some((q, k)),
        }
    }

    /// Which sides declare into namespace `ns`: true for the standard
    /// library, false for the program.
    pub fn namespace_sides(&self, ns: &str) -> Vec<bool> {
        let mut lines = Vec::new();
        for key in [ns.to_string(), hidden_key(ns)] {
            let Some(t) = self.namespaces.get(&key) else {
                continue;
            };
            lines.extend(t.struct_map.values().map(|&s| self.structs[s].line));
            lines.extend(t.enum_map.values().map(|&e| self.enums[e].line));
            lines.extend(t.alias_map.values().map(|&a| self.aliases[a].line));
            lines.extend(t.effect_map.values().map(|&e| self.effects[e].line));
            lines.extend(t.handler_map.values().map(|&h| self.handlers[h].line));
            lines.extend(t.global_map.values().map(|&g| self.nodes[g].line));
            lines.extend(
                t.function_map
                    .values()
                    .flatten()
                    .map(|&f| self.functions[f].line),
            );
        }
        let mut sides: Vec<bool> = lines.into_iter().map(|l| self.std_at(l)).collect();
        sides.sort();
        sides.dedup();
        sides
    }

    /// Whether the code at `l` is the standard library's own.
    pub fn std_at(&self, l: crate::diag::Line) -> bool {
        self.stdlib_file(l.file_idx)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Decl {
    Struct(StructId),
    Enum(EnumId),
    Alias(AliasId),
    Cap(EffectId),
    Handler(HandlerId),
    Global(NodeId),
    Fn(FnId),
}

/// The global namespace holds the namespaces' names, so a global
/// declaration named like a namespace is an error (§11.1).
pub fn check_namespace_names(ast: &mut Ast) {
    let mut names: Vec<String> = ast
        .namespaces
        .keys()
        .filter(|k| !k.is_empty() && !k.starts_with(['\u{0}', '\u{1}']))
        .cloned()
        .collect();
    names.sort();
    for n in names {
        let Some(t) = ast.find_ns("") else { return };
        let at = match t.kind_of(&n) {
            Some(NsKind::Global(g)) => ast.nodes[g].line,
            Some(NsKind::Fns) => ast.functions[t.function_map[&n][0]].name_at,
            Some(NsKind::Type) => match (t.struct_map.get(&n), t.enum_map.get(&n)) {
                (Some(&s), _) => ast.structs[s].name_at,
                (_, Some(&e)) => ast.enums[e].line,
                _ => ast.aliases[t.alias_map[&n]].line,
            },
            Some(NsKind::Capability) => ast.effects[t.effect_map[&n]].line,
            Some(NsKind::Handler) => ast.handlers[t.handler_map[&n]].name_at,
            _ => continue,
        };
        // A program's declaration hides a namespace only the standard
        // library declares into, and the other way about.
        let std = ast.std_at(at);
        if !ast.namespace_sides(&n).contains(&std) {
            continue;
        }
        let msg = format!("name already declared: {n} is a namespace");
        ast.report(crate::diag::Diagnostic::new(
            at.file_idx,
            at.line,
            at.col,
            msg,
        ));
    }
}

/// Moves each standard-library declaration of a name the program declares
/// in the same namespace, unless both declare functions, to the hidden
/// table, and puts the program's in the namespace's own (§11.1).
pub fn split_layers(ast: &mut Ast) {
    let mut by_name: HashMap<(String, String), Vec<(Decl, bool)>> = HashMap::new();
    let mut add = |ast: &Ast, ns: &str, name: &str, d: Decl, l: crate::diag::Line| {
        by_name
            .entry((ns.to_string(), name.to_string()))
            .or_default()
            .push((d, ast.stdlib_file(l.file_idx)));
    };
    for (i, s) in ast.structs.iter().enumerate() {
        if !s.unknown {
            add(ast, &s.ns, &s.name, Decl::Struct(i), s.line);
        }
    }
    for (i, e) in ast.enums.iter().enumerate() {
        add(ast, &e.ns, &e.name, Decl::Enum(i), e.line);
    }
    for (i, a) in ast.aliases.iter().enumerate() {
        add(ast, &a.ns, &a.name, Decl::Alias(i), a.line);
    }
    for (i, c) in ast.effects.iter().enumerate() {
        add(ast, &c.ns, &c.name, Decl::Cap(i), c.line);
    }
    for (i, h) in ast.handlers.iter().enumerate() {
        add(ast, &h.ns, &h.name, Decl::Handler(i), h.line);
    }
    for &g in &ast.globals {
        if let NodeKind::VarDecl { names, ns, .. } = &ast.nodes[g].kind
            && let Some(n) = names.first()
        {
            add(ast, ns, n, Decl::Global(g), ast.nodes[g].line);
        }
    }
    for (ns, t) in &ast.namespaces {
        if ns.starts_with('\u{0}') {
            continue;
        }
        for (name, fs) in &t.function_map {
            for &f in fs {
                add(ast, ns, name, Decl::Fn(f), ast.functions[f].line);
            }
        }
    }
    std_views(ast, &by_name);
    let mut keys: Vec<_> = by_name.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let decls = &by_name[&key];
        let both = decls.iter().any(|d| d.1) && decls.iter().any(|d| !d.1);
        let all_fns = decls.iter().all(|d| matches!(d.0, Decl::Fn(_)));
        if !both || all_fns {
            continue;
        }
        let (ns, name) = key;
        let mut decls = decls.clone();
        // The standard library's leave first, so the program's stay.
        decls.sort_by_key(|d| !d.1);
        for (d, std) in decls {
            let target = if std { hidden_key(&ns) } else { ns.clone() };
            if std {
                let t = ast.ns_mut(&ns);
                match d {
                    Decl::Struct(_) | Decl::Enum(_) | Decl::Alias(_) => {
                        // The program's, put back below, replace them.
                        t.struct_map.remove(&name);
                        t.enum_map.remove(&name);
                        t.alias_map.remove(&name);
                    }
                    Decl::Cap(_) => _ = t.effect_map.remove(&name),
                    Decl::Handler(_) => _ = t.handler_map.remove(&name),
                    Decl::Global(_) => _ = t.global_map.remove(&name),
                    Decl::Fn(f) => {
                        if let Some(v) = t.function_map.get_mut(&name) {
                            v.retain(|&g| g != f);
                            if v.is_empty() {
                                t.function_map.remove(&name);
                            }
                        }
                    }
                }
            }
            let t = ast.ns_mut(&target);
            match d {
                Decl::Struct(s) => _ = t.struct_map.insert(name.clone(), s),
                Decl::Enum(e) => _ = t.enum_map.insert(name.clone(), e),
                Decl::Alias(a) => _ = t.alias_map.insert(name.clone(), a),
                Decl::Cap(c) => _ = t.effect_map.insert(name.clone(), c),
                Decl::Handler(h) => _ = t.handler_map.insert(name.clone(), h),
                Decl::Global(g) => _ = t.global_map.insert(name.clone(), g),
                Decl::Fn(f) => {
                    let v = t.function_map.entry(name.clone()).or_default();
                    if !v.contains(&f) {
                        v.push(f);
                    }
                }
            }
        }
    }
}

/// Builds each namespace's table as `std` holds it: the standard library's
/// declarations of that namespace alone (§11.1).
fn std_views(ast: &mut Ast, by_name: &HashMap<(String, String), Vec<(Decl, bool)>>) {
    for ((ns, name), decls) in by_name {
        for &(d, std) in decls {
            if !std {
                continue;
            }
            let t = ast.ns_mut(&std_key(ns));
            match d {
                Decl::Struct(s) => _ = t.struct_map.insert(name.clone(), s),
                Decl::Enum(e) => _ = t.enum_map.insert(name.clone(), e),
                Decl::Alias(a) => _ = t.alias_map.insert(name.clone(), a),
                Decl::Cap(c) => _ = t.effect_map.insert(name.clone(), c),
                Decl::Handler(h) => _ = t.handler_map.insert(name.clone(), h),
                Decl::Global(g) => _ = t.global_map.insert(name.clone(), g),
                Decl::Fn(f) => t.function_map.entry(name.clone()).or_default().push(f),
            }
        }
    }
}

/// A qualifier is looked up as any name (§11.1): reports each qualified
/// name, in an expression or a type, whose qualifier means neither a
/// namespace nor a capability at namespace level; whether it reported any.
pub fn check_qualifiers(ast: &mut Ast) -> bool {
    let mut uses = Vec::new();
    for n in &ast.nodes {
        if let NodeKind::Ident { name, ns } = &n.kind {
            uses.push((name.clone(), ns.clone(), n.line));
        }
    }
    for t in &ast.types {
        if let TypeKind::Unresolved { name, ns, .. } = &t.kind {
            uses.push((name.clone(), ns.clone(), t.line));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut any = false;
    for (name, ns, at) in uses {
        let std = ast.std_at(at);
        let Some((q, k)) = ast.qualifier_blocked(&name, &ns, std) else {
            continue;
        };
        if at.line == 0 || !seen.insert((at.file_idx, at.line, at.col)) {
            continue;
        }
        let msg = format!("{q} is a {}, not a namespace", k.what());
        ast.report(crate::diag::Diagnostic::new(
            at.file_idx,
            at.line,
            at.col,
            msg,
        ));
        any = true;
    }
    any
}
