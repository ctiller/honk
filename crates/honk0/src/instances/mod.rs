//! Capability instances and pools (effects §3.7), as honk0 maps them onto
//! its older global-pool core before effects are lowered.
//!
//! Each `with g = H(args) { ... }` is instance K: every `var` parameter `p`
//! of `H` becomes a global `__iK_p` (so `g.nodes` names a global's
//! component path, as index and pool types need), `H` becomes `H__iK`
//! reading those globals, and the capability becomes `C__iK`, so that
//! `g::m(...)` reaches K's handler past any inner handler of `C`: one
//! whose members name `Self` is specialized to K, any other is a copy
//! whose handler also handles bare `C` (`surface.cap_alias`). A
//! function, struct, enum, or alias generic over an
//! instance (`G: C`) is specialized per instance it is used with
//! (`f<g>` calls `f__iK`), with `G.m` naming instance K's pool and `G::m`
//! calling `C__iK::m`. The originals are dropped.
//!
//! A borrowed grow-only array a member returns is a pool as well: it gets a
//! global `__iK_p` for types to name, which codegen keeps as a reference
//! the region binds to the lent array, while `H__iK`'s members use the
//! region's reference (`__iK_p__b`) as they used the parameter.
//!
//! This is not re-entrant: an instance's storage is one global, so a `with`
//! that recursion reaches again shares it. (A borrowed pool's reference is
//! put back as it was when its region ends.)

mod spec;
mod util;
mod walk;

use std::collections::HashMap;

use crate::ast::*;

/// An installed instance.
pub struct Inst {
    pub name: String,
    /// The capability its members are called through (`C` or `C__iK`).
    pub cap: String,
    /// Each pool (or reference) member's global path.
    pub pools: HashMap<String, String>,
    /// The capability its handler is for.
    pub orig: String,
}

/// A declaration generic over an instance: which parameter.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Decl {
    Fn(FnId),
    Struct(StructId),
    Enum(EnumId),
    Alias(AliasId),
}

/// Names (`g`, `G`, `Self`) standing for an instance.
pub type Env = HashMap<String, usize>;

pub struct Ctx<'a> {
    pub ast: &'a mut Ast,
    pub insts: Vec<Inst>,
    /// Generic declarations by qualified name, with their instance
    /// parameter's position and name.
    pub generic_fns: HashMap<String, Vec<(FnId, usize, String)>>,
    pub generic_types: HashMap<String, (Decl, usize, String)>,
    pub memo: HashMap<(Decl, usize), String>,
    pub caps: HashMap<(EffectId, usize), String>,
    /// Types naming an instance's pool that substitution replaced: no code
    /// refers to them any more, and their paths resolve nowhere.
    pub stale: Vec<TypeId>,
    /// The instances of each capability that was renamed for them.
    pub renamed: HashMap<String, Vec<usize>>,
    /// The global whose initializer is being walked: an instance installed
    /// there hoists its storage before it.
    pub cur_global: Option<NodeId>,
    /// The names `with` gives instances, and where a type named one out
    /// of its scope (reported once).
    pub inst_names: Vec<String>,
    pub out_of_scope: std::collections::HashSet<crate::diag::Line>,
}

/// The capability a generic bound names, if it is one.
pub fn bound_capability(ast: &Ast, g: &GenericParam) -> Option<EffectId> {
    let t = g.bound?;
    let (TypeKind::Unresolved { name, ns, .. } | TypeKind::Generic { name, ns, .. }) =
        &ast.types[t].kind
    else {
        return None;
    };
    let (leaf, q_ns, _) = split_name(name, ns);
    ast.find_ns(q_ns)?.effect_map.get(leaf).copied()
}

fn instance_param(ast: &Ast, generics: &[GenericParam]) -> Option<(usize, String)> {
    generics
        .iter()
        .position(|g| bound_capability(ast, g).is_some())
        .map(|i| (i, generics[i].name.clone()))
}

pub fn lower_instances(ast: &mut Ast) {
    let mut cx = Ctx {
        ast,
        insts: Vec::new(),
        generic_fns: HashMap::new(),
        generic_types: HashMap::new(),
        memo: HashMap::new(),
        caps: HashMap::new(),
        stale: Vec::new(),
        renamed: HashMap::new(),
        cur_global: None,
        inst_names: Vec::new(),
        out_of_scope: Default::default(),
    };
    cx.collect();
    if std::env::var_os("HONK0_DEBUG_INST").is_some() {
        eprintln!("fns {:?} types {:?}", cx.generic_fns, cx.generic_types);
    }
    if cx.ast.surface.with_instances.is_empty()
        && cx.generic_types.is_empty()
        && cx.generic_fns.is_empty()
    {
        return;
    }
    let mut inst_names: Vec<String> = cx.ast.surface.with_instances.values().cloned().collect();
    inst_names.sort();
    inst_names.dedup();
    cx.inst_names = inst_names;
    let n = cx.ast.functions.len();
    for f in 0..n {
        let sf = &cx.ast.functions[f];
        if sf.is_nested || cx.is_generic_fn(f) {
            continue;
        }
        // A top-level signature is outside every `with`.
        cx.fn_types(f, &Env::new());
        if let Some(b) = cx.ast.functions[f].body {
            cx.walk(b, &Env::new());
        }
    }
    for g in cx.ast.globals.clone() {
        cx.cur_global = Some(g);
        cx.walk(g, &Env::new());
    }
    cx.cur_global = None;
    cx.name_sole_instances();
    cx.drop_originals();
    // Every type still naming a pool through an instance name or generic
    // is a pre-substitution copy no code refers to (parsing also leaves
    // unreferenced ones, such as `T&` under `T&?`); none resolves.
    let mut names: std::collections::HashSet<String> =
        cx.insts.iter().map(|i| i.name.clone()).collect();
    names.insert("Self".into());
    names.extend(cx.generic_fns.values().flatten().map(|e| e.2.clone()));
    names.extend(cx.generic_types.values().map(|e| e.2.clone()));
    let root = |p: &str| p.split('.').next().unwrap_or("").to_string();
    let dropped: Vec<Decl> = cx.generic_types.values().map(|e| e.0).collect();
    for t in 0..cx.ast.types.len() {
        let gone = match &cx.ast.types[t].kind {
            TypeKind::Unresolved { name, ns, args, .. } => {
                !args.is_empty()
                    && cx
                        .generic_types
                        .contains_key(&Ast::qualified_name(ns, name))
            }
            TypeKind::Struct { st, .. } => dropped.contains(&Decl::Struct(*st)),
            TypeKind::Enum { en, .. } => dropped.contains(&Decl::Enum(*en)),
            _ => false,
        };
        if gone {
            cx.ast.types[t].kind = TypeKind::Void;
        }
    }
    for t in std::mem::take(&mut cx.stale)
        .into_iter()
        .chain(0..cx.ast.types.len())
    {
        let te = &mut cx.ast.types[t];
        if te
            .ix
            .as_ref()
            .is_some_and(|ix| names.contains(&root(&ix.name)))
        {
            te.ix = None;
        }
        if let TypeKind::Ref {
            pool_name, pool_ns, ..
        } = &mut te.kind
            && names.contains(&root(pool_name))
        {
            pool_name.clear();
            pool_ns.clear();
        }
    }
    // The specializations' names resolve as the parsed ones did.
    crate::resolve::resolve_type_names(cx.ast);
}

impl Ctx<'_> {
    fn collect(&mut self) {
        for (f, sf) in self.ast.functions.iter().enumerate() {
            if sf.is_nested {
                continue;
            }
            if let Some((i, g)) = instance_param(self.ast, &sf.generics) {
                self.generic_fns
                    .entry(sf.qname.clone())
                    .or_default()
                    .push((f, i, g));
            }
        }
        for (s, st) in self.ast.structs.iter().enumerate() {
            if let Some((i, g)) = instance_param(self.ast, &st.generics) {
                self.generic_types
                    .insert(st.qname.clone(), (Decl::Struct(s), i, g));
            }
        }
        for (e, en) in self.ast.enums.iter().enumerate() {
            if let Some((i, g)) = instance_param(self.ast, &en.generics) {
                self.generic_types
                    .insert(en.qname.clone(), (Decl::Enum(e), i, g));
            }
        }
        for (a, al) in self.ast.aliases.iter().enumerate() {
            if let Some((i, g)) = instance_param(self.ast, &al.generics) {
                self.generic_types
                    .insert(al.qname.clone(), (Decl::Alias(a), i, g));
            }
        }
    }

    pub fn is_generic_fn(&self, f: FnId) -> bool {
        self.generic_fns
            .values()
            .any(|v| v.iter().any(|e| e.0 == f))
    }

    /// A capability with one instance in the program is that instance's
    /// wherever it is named, as in functions the `with` merely calls.
    fn name_sole_instances(&mut self) {
        let sole: HashMap<String, String> = self
            .renamed
            .iter()
            .filter(|(_, ks)| ks.len() == 1)
            .map(|(o, ks)| (o.clone(), self.insts[ks[0]].cap.clone()))
            .collect();
        if sole.is_empty() {
            return;
        }
        for n in 0..self.ast.nodes.len() {
            let NodeKind::Ident { name, ns } = &self.ast.nodes[n].kind else {
                continue;
            };
            let (leaf, q_ns, qualified) = split_name(name, ns);
            if !qualified {
                continue;
            }
            if let Some(cap) = sole.get(q_ns) {
                self.ast.nodes[n].kind = NodeKind::Ident {
                    name: format!("{cap}::{leaf}"),
                    ns: String::new(),
                };
            }
        }
        for f in 0..self.ast.functions.len() {
            for i in 0..self.ast.functions[f].effects.len() {
                let e = &self.ast.functions[f].effects[i];
                if let Some(cap) = sole.get(&Ast::qualified_name(&e.ns, &e.name)) {
                    let (leaf, ns, _) = split_name(cap, "");
                    let (leaf, ns) = (leaf.to_string(), ns.to_string());
                    let e = &mut self.ast.functions[f].effects[i];
                    e.name = leaf;
                    e.ns = ns;
                }
            }
        }
    }

    /// Removes the generic originals from the tables and the declarations.
    fn drop_originals(&mut self) {
        let fns: Vec<FnId> = self.generic_fns.values().flatten().map(|e| e.0).collect();
        let types: Vec<Decl> = self.generic_types.values().map(|e| e.0).collect();
        let ast = &mut *self.ast;
        for t in ast.namespaces.values_mut() {
            for v in t.function_map.values_mut() {
                v.retain(|f| !fns.contains(f));
            }
            t.function_map.retain(|_, v| !v.is_empty());
            t.struct_map
                .retain(|_, s| !types.contains(&Decl::Struct(*s)));
            t.enum_map.retain(|_, e| !types.contains(&Decl::Enum(*e)));
            t.alias_map.retain(|_, a| !types.contains(&Decl::Alias(*a)));
        }
        ast.topdecls.retain(|&d| match ast.nodes[d].kind {
            NodeKind::FnDecl(f) => !fns.contains(&f),
            NodeKind::StructDecl(s) => !types.contains(&Decl::Struct(s)),
            NodeKind::EnumDecl(e) => !types.contains(&Decl::Enum(e)),
            NodeKind::AliasDecl(a) => !types.contains(&Decl::Alias(a)),
            _ => true,
        });
        for &f in &fns {
            ast.functions[f].broken = true;
            ast.functions[f].broken_sig = true;
        }
        for d in types {
            match d {
                Decl::Struct(s) => ast.structs[s].broken = true,
                Decl::Enum(e) => ast.enums[e].broken = true,
                _ => {}
            }
        }
    }

    /// A display name for diagnostics: `from` is shown as `to`.
    pub fn show(&mut self, from: String, to: String) {
        self.ast.surface.display.push((from, to));
    }
}
