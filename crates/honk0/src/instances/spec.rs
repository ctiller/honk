//! Types under instance names, specialized declarations, and the hoisted
//! pool identities and handler of an installation.

use std::collections::HashMap;

use super::util::*;
use super::{Ctx, Decl, Env, Inst};
use crate::ast::*;
use crate::clone::clone_tree;

/// `__iK_p`: instance K's storage for its handler's parameter `p`.
pub(super) fn storage(k: usize, p: &str) -> String {
    format!("__i{k}_{p}")
}

impl Ctx<'_> {
    /// A pool path `X.m.rest` with `X` an instance name: instance K's
    /// global path for member `m`.
    fn subst_path(&self, path: &str, env: &Env) -> Option<String> {
        let mut parts = path.splitn(3, '.');
        let (x, m) = (parts.next()?, parts.next()?);
        let k = self.named_instance(x, "", env)?;
        let base = self.insts[k]
            .pools
            .get(m)
            .cloned()
            .unwrap_or_else(|| storage(k, m));
        Some(match parts.next() {
            Some(rest) => format!("{base}.{rest}"),
            None => base,
        })
    }

    /// A pool an index, bound, or pool-relative type names never shrinks,
    /// so no `excl` member may cover it (effects §3.7).
    fn indexed_pool_excl(&mut self, path: &str, env: &Env, at: crate::diag::Line) {
        let mut parts = path.split('.');
        let (Some(x), Some(m)) = (parts.next(), parts.next()) else {
            return;
        };
        let Some(k) = self.named_instance(x, "", env) else {
            return;
        };
        let (leaf, ns, _) = split_name(&self.insts[k].orig, "");
        let Some(e) = self
            .ast
            .find_ns(ns)
            .and_then(|t| t.effect_map.get(leaf))
            .copied()
        else {
            return;
        };
        let cover = self.ast.effects[e]
            .members
            .iter()
            .find_map(|d| match &d.excl {
                Some(ps) if ps.is_empty() => Some("excl".to_string()),
                Some(ps) if ps.iter().any(|p| p == m) => Some(format!("excl({m})")),
                _ => None,
            });
        if let Some(c) = cover {
            let msg = format!(
                "an index type names {x}.{m}, so {x}.{m} never shrinks: {c} cannot cover it"
            );
            self.ast.report(crate::diag::Diagnostic::new(
                at.file_idx,
                at.line,
                at.col,
                msg,
            ));
        }
    }

    /// A type naming an instance "exists only where its instance's name is
    /// in scope" (effects §3.7): inside the `with` installing it.
    fn scope_check(&mut self, t: TypeId, env: &Env) {
        for g in self.inst_names.clone() {
            if env.contains_key(&g) {
                continue;
            }
            let Some(at) = names_at(self.ast, t, &g) else {
                continue;
            };
            if self.out_of_scope.insert(at) {
                let msg = format!(
                    "no instance {g} is in scope here: a type naming an instance exists only inside the `with` that installs it (effects §3.7)"
                );
                self.ast.report(crate::diag::Diagnostic::new(
                    at.file_idx,
                    at.line,
                    at.col,
                    msg,
                ));
            }
        }
    }

    /// `t` with the instances `env` names substituted: `Node<g>` is the
    /// specialization `Node__iK`, `u32 in g.nodes` names K's pool.
    pub fn subst(&mut self, t: TypeId, env: &Env) -> TypeId {
        self.scope_check(t, env);
        if env.is_empty() {
            return t;
        }
        let mut te = self.ast.types[t].clone();
        let mut changed = false;
        if let Some(ix) = &mut te.ix
            && let Some(p) = self.subst_path(&format!("{}{}", qual(&ix.ns), ix.name), env)
        {
            let (shown, at) = (ix.name.clone(), ix.at);
            self.indexed_pool_excl(&shown, env, if at.line > 0 { at } else { te.line });
            ix.name = p;
            ix.ns.clear();
            changed = true;
        }
        match &mut te.kind {
            // By lowering, other names with arguments are resolved to Struct
            // or Enum, and a type parameter takes none: what is left names an
            // instance as its argument.
            TypeKind::Unresolved { name, ns, args, .. } => {
                let q = Ast::qualified_name(ns, name);
                let generic = self.generic_types.get(&q).map(|e| (e.0, e.1));
                let mut out = Vec::new();
                let mut target = None;
                for (i, &a) in args.iter().enumerate() {
                    if let Some((d, pos)) = generic
                        && pos == i
                        && let Some(k) = self.inst_arg(a, env)
                    {
                        target = Some((d, k));
                        continue;
                    }
                    out.push(a);
                }
                *args = out;
                if let Some((d, k)) = target {
                    *name = self.spec(d, k);
                    ns.clear();
                    changed = true;
                }
            }
            TypeKind::Struct { st, args, inst } => {
                let q = self.ast.structs[*st].qname.clone();
                let (a2, target) = self.decl_args(&q, args.clone(), env);
                changed |= a2 != *args;
                *args = a2;
                if let Some((d, k)) = target {
                    let s = self.spec(d, k);
                    let (leaf, qns, _) = split_name(&s, "");
                    if let Some(&id) = self.ast.find_ns(qns).and_then(|t| t.struct_map.get(leaf)) {
                        *st = id;
                        *inst = None;
                        changed = true;
                    }
                }
            }
            TypeKind::Enum { en, args, inst, .. } => {
                let q = self.ast.enums[*en].qname.clone();
                let (a2, target) = self.decl_args(&q, args.clone(), env);
                changed |= a2 != *args;
                *args = a2;
                if let Some((d, k)) = target {
                    let s = self.spec(d, k);
                    let (leaf, qns, _) = split_name(&s, "");
                    if let Some(&id) = self.ast.find_ns(qns).and_then(|t| t.enum_map.get(leaf)) {
                        *en = id;
                        *inst = None;
                        changed = true;
                    }
                }
            }
            TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => {
                let s2 = self.subst(*sub, env);
                changed |= s2 != *sub;
                *sub = s2;
            }
            TypeKind::Ref {
                sub,
                pool_name,
                pool_ns,
                ..
            } => {
                let s2 = self.subst(*sub, env);
                changed |= s2 != *sub;
                *sub = s2;
                if let Some(p) = self.subst_path(&format!("{}{}", qual(pool_ns), pool_name), env) {
                    let shown = pool_name.clone();
                    self.indexed_pool_excl(&shown, env, te.line);
                    *pool_name = p;
                    pool_ns.clear();
                    changed = true;
                }
            }
            TypeKind::Variant { adt, .. } => {
                let a2 = self.subst(*adt, env);
                changed |= a2 != *adt;
                *adt = a2;
            }
            // (A function type occurs only as a bound, which is not
            // substituted; refinements are erased before lowering.)
            _ => {}
        }
        if !changed {
            return t;
        }
        if self.ast.types[t].ix.is_some() || matches!(self.ast.types[t].kind, TypeKind::Ref { .. })
        {
            self.stale.push(t);
        }
        te.detail_id = self.ast.alloc_detail_id();
        te.twin = None;
        self.ast.types.push(te);
        let new_t = self.ast.types.len() - 1;
        if let Some(&l) = self.ast.surface.pool_at.get(&t) {
            self.ast.surface.pool_at.insert(new_t, l);
        }
        new_t
    }

    /// A generic declaration's arguments under `env`: the instance one
    /// removed (the specialization to make), the rest substituted.
    fn decl_args(
        &mut self,
        q: &str,
        args: Vec<TypeId>,
        env: &Env,
    ) -> (Vec<TypeId>, Option<(Decl, usize)>) {
        let generic = self.generic_types.get(q).map(|e| (e.0, e.1));
        let mut out = Vec::new();
        let mut target = None;
        for (i, a) in args.into_iter().enumerate() {
            if let Some((d, pos)) = generic
                && pos == i
                && let Some(k) = self.inst_arg(a, env)
            {
                target = Some((d, k));
                continue;
            }
            out.push(self.subst(a, env));
        }
        // `Cell { .. }` for `Cell<G: Pools>`: the innermost instance of
        // Pools in scope, as the expected type would supply it.
        if target.is_none()
            && let Some((d, pos)) = generic
            && out.len() == pos
            && out.len() + 1 == self.decl_generics(d).len()
            && let Some(c) = self.decl_generics(d)[pos].bound
            && let Some(k) = self.innermost_of(c, env)
        {
            target = Some((d, k));
        }
        (out, target)
    }

    fn decl_generics(&self, d: Decl) -> &[GenericParam] {
        match d {
            Decl::Fn(f) => &self.ast.functions[f].generics,
            Decl::Struct(s) => &self.ast.structs[s].generics,
            Decl::Enum(e) => &self.ast.enums[e].generics,
            Decl::Alias(a) => &self.ast.aliases[a].generics,
        }
    }

    /// The innermost instance in `env` of the capability type `c` names.
    fn innermost_of(&self, c: TypeId, env: &Env) -> Option<usize> {
        let (TypeKind::Unresolved { name, ns, .. } | TypeKind::Generic { name, ns, .. }) =
            &self.ast.types[c].kind
        else {
            return None;
        };
        let q = crate::lower_effects::effect_qname(self.ast, name, ns);
        env.values()
            .copied()
            .filter(|&k| self.insts[k].orig == q)
            .max()
    }

    fn fields(&mut self, mut fs: Vec<Field>, env: &Env) -> Vec<Field> {
        for f in &mut fs {
            f.ty = f.ty.map(|t| self.subst(t, env));
            if let Some(d) = f.default_val {
                let d2 = clone_tree(self.ast, d);
                self.walk(d2, env);
                f.default_val = Some(d2);
            }
        }
        fs
    }

    /// The specialization of `d` for instance `k`, made once.
    pub fn spec(&mut self, d: Decl, k: usize) -> String {
        if let Some(s) = self.memo.get(&(d, k)) {
            return s.clone();
        }
        let (qname, ns, name, pos, g) = self.decl_info(d);
        let new_name = format!("{name}__i{k}");
        let new_q = Ast::qualified_name(&ns, &new_name);
        self.memo.insert((d, k), new_q.clone());
        let shown = format!("{}<{}>", qname, self.insts[k].name);
        let env: Env = HashMap::from([(g.clone(), k)]);
        match d {
            Decl::Fn(f) => {
                self.show(new_q.clone(), qname.clone());
                let mut sf = self.ast.functions[f].clone();
                sf.name = new_name.clone();
                sf.qname = new_q.clone();
                sf.generics.remove(pos);
                sf.specs.clear();
                let id = self.ast.functions.len();
                self.ast.functions.push(sf);
                self.ast
                    .surface
                    .fn_inst
                    .insert(new_name.clone(), (k, g.clone()));
                self.fn_types(id, &env);
                if let Some(b) = self.ast.functions[id].body {
                    let b2 = clone_tree(self.ast, b);
                    crate::lower_effects::retarget_returns(self.ast, b2, &name, &new_name);
                    self.ast.functions[id].body = Some(b2);
                    self.walk(b2, &env);
                }
                self.ast
                    .ns_mut(&ns)
                    .function_map
                    .entry(new_name)
                    .or_default()
                    .push(id);
                let line = self.ast.functions[id].line;
                let node = self.ast.new_node(NodeKind::FnDecl(id), line);
                self.ast.topdecls.push(node);
            }
            Decl::Struct(s) => {
                self.ast
                    .surface
                    .fn_inst
                    .insert(new_name.clone(), (k, g.clone()));
                self.show(new_q.clone(), shown);
                let mut st = self.ast.structs[s].clone();
                st.name = new_name.clone();
                st.qname = new_q.clone();
                st.generics.remove(pos);
                st.insts.clear();
                let id = self.ast.structs.len();
                self.ast.structs.push(st);
                self.ast.ns_mut(&ns).struct_map.insert(new_name, id);
                let fs = self.fields(self.ast.structs[id].fields.clone(), &env);
                self.ast.structs[id].fields = fs;
                let line = self.ast.structs[id].line;
                let node = self.ast.new_node(NodeKind::StructDecl(id), line);
                self.ast.topdecls.push(node);
            }
            Decl::Enum(e) => {
                self.show(new_q.clone(), shown);
                let mut en = self.ast.enums[e].clone();
                en.name = new_name.clone();
                en.qname = new_q.clone();
                en.generics.remove(pos);
                en.insts.clear();
                let id = self.ast.enums.len();
                self.ast.enums.push(en);
                self.ast.ns_mut(&ns).enum_map.insert(new_name, id);
                for v in 0..self.ast.enums[id].variants.len() {
                    let fs = self.fields(self.ast.enums[id].variants[v].fields.clone(), &env);
                    self.ast.enums[id].variants[v].fields = fs;
                }
                let line = self.ast.enums[id].line;
                let node = self.ast.new_node(NodeKind::EnumDecl(id), line);
                self.ast.topdecls.push(node);
            }
            Decl::Alias(a) => {
                let mut al = self.ast.aliases[a].clone();
                al.name = new_name.clone();
                al.qname = new_q.clone();
                al.generics.remove(pos);
                al.ty = self.subst(al.ty, &env);
                let id = self.ast.aliases.len();
                self.ast.aliases.push(al);
                self.ast.ns_mut(&ns).alias_map.insert(new_name, id);
            }
        }
        new_q
    }

    fn decl_info(&self, d: Decl) -> (String, String, String, usize, String) {
        let (qname, ns, name) = match d {
            Decl::Fn(f) => {
                let sf = &self.ast.functions[f];
                (sf.qname.clone(), sf.ns.clone(), sf.name.clone())
            }
            Decl::Struct(s) => {
                let st = &self.ast.structs[s];
                (st.qname.clone(), st.ns.clone(), st.name.clone())
            }
            Decl::Enum(e) => {
                let en = &self.ast.enums[e];
                (en.qname.clone(), en.ns.clone(), en.name.clone())
            }
            Decl::Alias(a) => {
                let al = &self.ast.aliases[a];
                (al.qname.clone(), al.ns.clone(), al.name.clone())
            }
        };
        let (pos, g) = match d {
            Decl::Fn(f) => self.generic_fns[&qname]
                .iter()
                .find(|e| e.0 == f)
                .map(|e| (e.1, e.2.clone()))
                .unwrap(),
            _ => {
                let e = &self.generic_types[&qname];
                (e.1, e.2.clone())
            }
        };
        (qname, ns, name, pos, g)
    }

    /// Instance K of handler `h`: its storage hoisted to globals, its
    /// capability specialized if its members name `Self`, and `h` itself
    /// specialized. Returns the handler to install, the arguments its
    /// remaining parameters take, and the statements that start the region.
    pub fn instance(
        &mut self,
        h: HandlerId,
        g: String,
        args: Vec<NodeId>,
        outer: &Env,
    ) -> (String, Vec<NodeId>, Vec<NodeId>) {
        let k = self.insts.len();
        let hd = self.ast.handlers[h].clone();
        let cap_q = crate::lower_effects::effect_qname(self.ast, &hd.effect_name, &hd.ns);
        let (cleaf, cns, _) = split_name(&cap_q, "");
        let cap_id = self
            .ast
            .find_ns(cns)
            .and_then(|t| t.effect_map.get(cleaf).copied());
        // Keep handler parameters in the region. Only a pool's identity is
        // global: its slot points at this invocation's local storage.
        let pooled: Vec<Param> = hd
            .params
            .iter()
            .map(|p| {
                let mut p = p.clone();
                p.is_var |= grow_ref(self.ast, p.ty).is_some();
                p
            })
            .collect();
        let mut bindings = Vec::new();
        let mut pools = HashMap::new();
        for m in &hd.members {
            let Some(path) = member_path(self.ast, m, &pooled, k) else {
                continue;
            };
            let Some(t) = cap_id
                .and_then(|c| {
                    self.ast.effects[c]
                        .members
                        .iter()
                        .find(|cm| cm.name == m.name)
                        .and_then(|cm| cm.rets.first())
                        .copied()
                })
                .and_then(|t| grow_ref(self.ast, Some(t)))
            else {
                continue;
            };
            let global = storage(k, &m.name);
            pools.insert(m.name.clone(), global.clone());
            bindings.push((m.name.clone(), path, global, t));
        }
        self.ast
            .surface
            .inst_caps
            .insert(g.clone(), cleaf.to_string());
        self.insts.push(Inst {
            name: g.clone(),
            cap: cap_q.clone(),
            orig: cap_q.clone(),
            pools,
        });
        let env: Env = HashMap::from([("Self".to_string(), k), (cap_q.clone(), k)]);
        if let Some(c) = cap_id {
            self.insts[k].cap = self.own_cap(c, k, &env);
        }
        for (i, &a) in args.iter().enumerate() {
            // Supply omitted arguments before instance specialization drops
            // the unspecialized declaration. Initializers still see outer.
            if let Some(pt) = hd.params.get(i).and_then(|p| p.ty)
                && let NodeKind::StructLit { ty, .. } = self.ast.nodes[a].kind
                && let TypeKind::Struct { st, args, .. } = &self.ast.types[ty].kind
                && args.is_empty()
                && !self.ast.structs[*st].generics.is_empty()
                && let TypeKind::Struct { st: pst, .. } = self.ast.types[pt].kind
                && *st == pst
            {
                let t = self.subst(pt, &env);
                if let NodeKind::StructLit { ty, .. } = &mut self.ast.nodes[a].kind {
                    *ty = t;
                }
            }
            self.walk(a, outer);
        }
        let renames: HashMap<String, String> = hd
            .params
            .iter()
            .map(|p| (p.name.clone(), storage(k, &format!("arg_{}", p.name))))
            .collect();
        // A direct handler parameter returned by exactly one capability
        // member denotes that member's storage. Keep this identity on its
        // instance-unique renamed binding, rather than substituting
        // generated identifier text in a completed diagnostic.
        for p in &hd.params {
            let root = storage(k, &p.name);
            let members: Vec<&str> = hd
                .members
                .iter()
                .filter(|m| member_path(self.ast, m, &pooled, k).as_deref() == Some(root.as_str()))
                .map(|m| m.name.as_str())
                .collect();
            if let [member] = members.as_slice() {
                let shown = format!("{g}.{member}");
                self.ast
                    .surface
                    .local_display
                    .insert((p.line, renames[&p.name].clone()), shown);
            }
        }
        let mut entry = Vec::new();
        for (member, path, global, t) in bindings {
            let t = self.subst(t, &env);
            let init = empty_like(self.ast, hd.members[0].body);
            self.hoist(global.clone(), Some(t), init);
            self.show(global.clone(), format!("{g}.{member}"));
            let local = format!("{global}__b");
            self.show(local.clone(), format!("{g}.{member}"));
            self.ast
                .surface
                .pool_capabilities
                .insert(global.clone(), cap_q.clone());
            self.ast
                .surface
                .borrowed_pools
                .insert(local.clone(), global);
            let line = self.ast.nodes[init].line;
            let path = path.replacen(&format!("__i{k}_"), &format!("__i{k}_arg_"), 1);
            let mut parts = path.split('.');
            let mut value = self.ast.new_node(
                NodeKind::Ident {
                    name: parts.next().unwrap().to_string(),
                    ns: String::new(),
                },
                line,
            );
            for part in parts {
                value = self.ast.new_node(
                    NodeKind::Dot {
                        obj: value,
                        name: part.to_string(),
                        ns: String::new(),
                        incomplete: false,
                    },
                    line,
                );
            }
            let decl = self.ast.new_node(
                NodeKind::VarDecl {
                    is_var: false,
                    is_const: false,
                    is_global: false,
                    is_pub: false,
                    by_ref: false,
                    results: false,
                    names: vec![local],
                    ns: String::new(),
                    ty: None,
                    inits: vec![value],
                    doc: String::new(),
                },
                line,
            );
            entry.push(decl);
        }
        let mut h2 = hd.clone();
        h2.name = format!("{}__i{k}", hd.name);
        h2.qname = Ast::qualified_name(&hd.ns, &h2.name);
        h2.effect_name = self.insts[k].cap.clone();
        h2.params = self.params(hd.params.clone(), &env);
        for p in &mut h2.params {
            p.name = renames[&p.name].clone();
        }
        for m in &mut h2.members {
            let b = clone_tree(self.ast, m.body);
            super::rename::member(self.ast, b, &m.params, &renames);
            m.params = self.params(m.params.clone(), &env);
            m.body = b;
        }
        let hid = self.ast.handlers.len();
        let hname = h2.name.clone();
        let hq = h2.qname.clone();
        let bodies: Vec<NodeId> = h2.members.iter().map(|m| m.body).collect();
        self.ast.handlers.push(h2);
        self.ast.ns_mut(&hd.ns).handler_map.insert(hname, hid);
        self.show(hq.clone(), hd.qname.clone());
        for b in bodies {
            self.walk(b, &env);
        }
        (hq, args, entry)
    }

    /// A typed global identity emitted as a region-bound reference slot.
    fn hoist(&mut self, gname: String, ty: Option<TypeId>, init: NodeId) {
        let line = self.ast.nodes[init].line;
        let decl = self.ast.new_node(
            NodeKind::VarDecl {
                is_var: true,
                is_const: false,
                is_global: true,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![gname.clone()],
                ns: String::new(),
                ty,
                inits: vec![init],
                doc: String::new(),
            },
            line,
        );
        // Before the global whose initializer installs the instance; an
        // instance in a function, which any global's initializer may
        // call, before every global (its storage starts empty, §11.1).
        let before = |v: &Vec<NodeId>| self.cur_global.and_then(|g| v.iter().position(|&x| x == g));
        let i = before(&self.ast.globals).unwrap_or(0);
        self.ast.globals.insert(i, decl);
        match before(&self.ast.topdecls) {
            Some(i) => self.ast.topdecls.insert(i, decl),
            None => self.ast.topdecls.push(decl),
        }
        self.ast.ns_mut("").global_map.insert(gname, decl);
    }

    /// Instance K's own capability: `g::m(...)` reaches its handler only,
    /// whatever handler of the capability is innermost (effects §3.7).
    /// One whose members name `Self` is specialized to K; any other is
    /// a copy `C__iK` whose handler handles `C` too.
    pub fn own_cap(&mut self, c: EffectId, k: usize, env: &Env) -> String {
        let named_self = self.mentions_self(c)
            || self.ast.effects[c].members.iter().any(|m| {
                m.rets
                    .iter()
                    .chain(m.params.iter().filter_map(|p| p.ty.as_ref()))
                    .any(|&t| {
                        names(self.ast, t, &self.ast.effects[c].qname)
                            || super::ambient::type_depends_on(self.ast, t, c)
                    })
            });
        let c2 = self.spec_cap(c, k, env, named_self);
        if !named_self {
            let orig = self.ast.effects[c].qname.clone();
            self.ast.surface.cap_alias.insert(c2.clone(), orig);
        }
        c2
    }

    pub fn mentions_self(&self, c: EffectId) -> bool {
        let m = &self.ast.effects[c].members;
        m.iter().any(|m| {
            m.rets
                .iter()
                .chain(m.params.iter().filter_map(|p| p.ty.as_ref()))
                .any(|&t| names(self.ast, t, "Self"))
        })
    }

    pub fn spec_cap(&mut self, c: EffectId, k: usize, env: &Env, specialize: bool) -> String {
        if let Some(s) = self.caps.get(&(c, k)) {
            return s.clone();
        }
        let mut e = self.ast.effects[c].clone();
        e.name = format!("{}__i{k}", e.name);
        e.qname = Ast::qualified_name(&e.ns, &e.name);
        for m in e.members.iter_mut().filter(|_| specialize) {
            m.params = self.params(m.params.clone(), env);
            m.rets = m
                .rets
                .clone()
                .into_iter()
                .map(|t| self.subst(t, env))
                .collect();
            m.default = None;
        }
        let q = e.qname.clone();
        let (ns, name) = (e.ns.clone(), e.name.clone());
        let orig = self.ast.effects[c].qname.clone();
        let id = self.ast.effects.len();
        self.ast.effects.push(e);
        self.ast.ns_mut(&ns).effect_map.insert(name, id);
        self.caps.insert((c, k), q.clone());
        self.show(q.clone(), orig);
        q
    }
}
