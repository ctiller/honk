//! Types and calls specialized under each ambient handler installation.

use super::{Ctx, Decl, Env};
use crate::ast::*;
use crate::clone::children;

impl Ctx<'_> {
    /// Resolve a concrete capability by qualified name; generic parameters
    /// retain their local name when the namespace has no such declaration.
    pub fn named_instance(&self, name: &str, ns: &str, env: &Env) -> Option<usize> {
        let (leaf, scope, _) = split_name(name, ns);
        env.get(&Ast::qualified_name(scope, leaf))
            .copied()
            .or_else(|| {
                (!self.declares_type(scope, leaf))
                    .then(|| env.get(leaf).copied())
                    .flatten()
            })
    }

    /// The instance a type argument names, if it names one in `env`.
    pub fn inst_arg(&self, t: TypeId, env: &Env) -> Option<usize> {
        match &self.ast.types[t].kind {
            TypeKind::Unresolved { name, ns, args, .. }
            | TypeKind::Generic { name, ns, args, .. }
                if args.is_empty() =>
            {
                self.named_instance(name, ns, env)
            }
            _ => None,
        }
    }

    /// Whether namespace `ns` declares a type `name`: if not, `ns::name`
    /// is the file's own spelling of a generic or `Self`.
    pub fn declares_type(&self, ns: &str, name: &str) -> bool {
        self.ast.find_ns(ns).is_some_and(|t| {
            t.struct_map.contains_key(name)
                || t.enum_map.contains_key(name)
                || t.alias_map.contains_key(name)
                || t.effect_map.contains_key(name)
        })
    }

    pub fn walk(&mut self, n: NodeId, env: &Env) {
        if let NodeKind::WithExpr { inline_tyargs, .. } = self.ast.nodes[n].kind.clone() {
            let args = inline_tyargs
                .into_iter()
                .map(|t| self.subst(t, env))
                .collect();
            if let NodeKind::WithExpr { inline_tyargs, .. } = &mut self.ast.nodes[n].kind {
                *inline_tyargs = args;
            }
        }
        if let Some(g) = self.ast.surface.with_instances.get(&n).cloned() {
            return self.install(n, g, env);
        }
        if let Some(cap) = self.ambient_pool(n) {
            return self.install(n, cap, env);
        }
        let kind = self.ast.nodes[n].kind.clone();
        match kind {
            NodeKind::Block { stmts, tail, .. } => {
                self.walk_nested_block(&stmts, tail, env);
                return;
            }
            NodeKind::FnDecl(f) => {
                self.walk_nested_declaration(f, env);
                return;
            }
            NodeKind::Ident { .. } => {
                self.bind_nested(n, env);
            }
            NodeKind::Call { callee, tyargs, .. } => self.call(n, callee, tyargs, env),
            NodeKind::VarDecl { ty: Some(t), .. } => {
                let t2 = self.subst(t, env);
                if let NodeKind::VarDecl { ty, .. } = &mut self.ast.nodes[n].kind {
                    *ty = Some(t2);
                }
            }
            NodeKind::AsCast { ty, .. } => {
                let t2 = self.subst(ty, env);
                if let NodeKind::AsCast { ty, .. } = &mut self.ast.nodes[n].kind {
                    *ty = t2;
                }
            }
            NodeKind::StructLit { ty, .. } => {
                let t2 = self.subst(ty, env);
                if let NodeKind::StructLit { ty, .. } = &mut self.ast.nodes[n].kind {
                    *ty = t2;
                }
            }
            NodeKind::ForLoop {
                var_type, idx_type, ..
            } => {
                let v = var_type.map(|t| self.subst(t, env));
                let i = idx_type.map(|t| self.subst(t, env));
                if let NodeKind::ForLoop {
                    var_type, idx_type, ..
                } = &mut self.ast.nodes[n].kind
                {
                    *var_type = v;
                    *idx_type = i;
                }
            }
            NodeKind::FunVal { params, .. } => {
                let ps = self.params(params, env);
                if let NodeKind::FunVal { params, .. } = &mut self.ast.nodes[n].kind {
                    *params = ps;
                }
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.walk(c, env);
        }
    }

    pub fn ambient_pool(&self, n: NodeId) -> Option<String> {
        let NodeKind::WithExpr {
            handler_name,
            is_inline,
            body,
            ..
        } = &self.ast.nodes[n].kind
        else {
            return None;
        };
        let cap = if *is_inline {
            crate::lower_effects::effect_qname(self.ast, handler_name, "")
        } else {
            let h = crate::lower_effects::named_handler(self.ast, handler_name)?;
            let hd = &self.ast.handlers[h];
            crate::lower_effects::effect_qname(self.ast, &hd.effect_name, &hd.ns)
        };
        let (leaf, ns, _) = split_name(&cap, "");
        let c = *self.ast.find_ns(ns)?.effect_map.get(leaf)?;
        let has_pool = self.ast.effects[c].members.iter().any(|m| {
            m.rets
                .iter()
                .any(|&t| super::util::grow_ref(self.ast, Some(t)).is_some())
        });
        // An installation of a capability with no pool still binds an
        // instance for the capability-generic declarations its body uses
        // (effects §3.7).
        let needed = if has_pool {
            !*is_inline || super::pool_dependencies::needed(self.ast, *body, c)
        } else {
            super::pool_dependencies::generic_needed(self.ast, *body, c)
        };
        if !needed {
            return None;
        }
        Some(cap)
    }

    pub fn params(&mut self, mut ps: Vec<Param>, env: &Env) -> Vec<Param> {
        for p in &mut ps {
            p.ty = p.ty.map(|t| self.subst(t, env));
        }
        ps
    }

    /// A nested function's signature under `env`.
    pub fn fn_types(&mut self, f: FnId, env: &Env) {
        let params = self.params(self.ast.functions[f].params.clone(), env);
        let rets: Vec<TypeId> = self.ast.functions[f].rets.clone();
        let rets = rets.into_iter().map(|t| self.subst(t, env)).collect();
        let effects = self.row(self.ast.functions[f].effects.clone(), env);
        let sf = &mut self.ast.functions[f];
        sf.params = params;
        sf.rets = rets;
        sf.effects = effects;
    }

    /// A row with each instance name replaced by its capability.
    pub fn row(&mut self, row: Vec<EffectRef>, env: &Env) -> Vec<EffectRef> {
        row.into_iter()
            .map(|mut e| {
                if let Some(k) = self.named_instance(&e.name, &e.ns, env) {
                    let (leaf, ns, _) = split_name(&self.insts[k].cap, "");
                    e.name = leaf.to_string();
                    e.ns = ns.to_string();
                }
                e
            })
            .collect()
    }

    fn call(&mut self, n: NodeId, callee: NodeId, tyargs: Vec<TypeId>, env: &Env) {
        self.ast.nodes[callee].cap_type =
            self.ast.nodes[callee].cap_type.map(|t| self.subst(t, env));
        if self
            .ast
            .surface
            .local_functions
            .contains_key(&crate::clone::origin_of(self.ast, callee))
        {
            let args = tyargs.into_iter().map(|t| self.subst(t, env)).collect();
            if let NodeKind::Call { tyargs, .. } = &mut self.ast.nodes[n].kind {
                *tyargs = args;
            }
            return;
        }
        let NodeKind::Ident { name, ns } = self.ast.nodes[callee].kind.clone() else {
            let t2: Vec<TypeId> = tyargs.iter().map(|&t| self.subst(t, env)).collect();
            if let NodeKind::Call { tyargs, .. } = &mut self.ast.nodes[n].kind {
                *tyargs = t2;
            }
            self.method_call(callee, env);
            return;
        };
        let (leaf, q_ns, _) = split_name(&name, &ns);
        let (leaf, q_ns) = (leaf.to_string(), q_ns.to_string());
        // g::m(...) and G::m(...): a member of the instance's capability.
        let scope = if name.starts_with("::") { "" } else { &ns };
        if let Some(k) = self.named_instance(&q_ns, scope, env) {
            let cap = self.insts[k].cap.clone();
            self.ast
                .surface
                .written_callee
                .entry(callee)
                .or_insert_with(|| name.clone());
            self.ast.nodes[callee].kind = NodeKind::Ident {
                name: format!("{cap}::{leaf}"),
                ns: String::new(),
            };
        }
        let mut new_tyargs = Vec::new();
        let mut target = None;
        let q = Ast::qualified_name(&q_ns, &leaf);
        let cands = self.generic_fns.get(&q).cloned().unwrap_or_default();
        for (i, &t) in tyargs.iter().enumerate() {
            if let Some(k) = self.inst_arg(t, env)
                && cands.iter().any(|c| c.1 == i)
            {
                target = Some((i, k));
                continue;
            }
            new_tyargs.push(self.subst(t, env));
        }
        // An instance the arguments carry is the one in scope, when one is.
        if target.is_none() && !cands.is_empty() {
            let mut ks: Vec<usize> = env.values().copied().collect();
            ks.sort();
            ks.dedup();
            if let [k] = ks[..]
                && cands.iter().all(|c| c.1 >= tyargs.len())
            {
                target = Some((cands[0].1, k));
            }
        }
        if let Some((i, k)) = target {
            let mut spec = String::new();
            for &(f, _, _) in cands.iter().filter(|c| c.1 == i) {
                spec = self.spec(Decl::Fn(f), k);
            }
            self.ast.nodes[callee].kind = NodeKind::Ident {
                name: spec,
                ns: String::new(),
            };
        }
        if let NodeKind::Call { tyargs, .. } = &mut self.ast.nodes[n].kind {
            *tyargs = new_tyargs;
        }
    }

    /// `x.f(...)` for an `f` generic over an instance, with one in scope.
    fn method_call(&mut self, callee: NodeId, env: &Env) {
        let NodeKind::Dot {
            name,
            ns,
            obj,
            incomplete,
        } = self.ast.nodes[callee].kind.clone()
        else {
            return;
        };
        let cands = self.generic_fns.get(&name).cloned().unwrap_or_default();
        let mut ks: Vec<usize> = env.values().copied().collect();
        ks.sort();
        ks.dedup();
        let (Some(&(_, i, _)), [k]) = (cands.first(), &ks[..]) else {
            return;
        };
        let mut spec = String::new();
        for &(f, _, _) in cands.iter().filter(|c| c.1 == i) {
            spec = self.spec(Decl::Fn(f), *k);
        }
        self.ast.nodes[callee].kind = NodeKind::Dot {
            obj,
            name: spec,
            ns,
            incomplete,
        };
    }

    /// `with g = H(args) { body }`: instance K.
    fn install(&mut self, n: NodeId, g: String, env: &Env) {
        let NodeKind::WithExpr {
            handler_name,
            handler_args,
            body,
            is_inline,
            ..
        } = self.ast.nodes[n].kind.clone()
        else {
            return;
        };
        let Some(h) =
            crate::lower_effects::named_handler(self.ast, &handler_name).filter(|_| !is_inline)
        else {
            return self.install_inline(n, g, env);
        };
        let k = self.insts.len();
        let (h2, args, entry) = self.instance(h, g.clone(), handler_args, env);
        if let NodeKind::WithExpr {
            handler_name,
            handler_args,
            ..
        } = &mut self.ast.nodes[n].kind
        {
            *handler_name = h2;
            *handler_args = args;
        }
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            for (i, s) in entry.into_iter().enumerate() {
                stmts.insert(i, s);
            }
        }
        let mut inner = env.clone();
        inner.insert(g, k);
        let orig =
            crate::lower_effects::effect_qname(self.ast, &self.ast.handlers[h].effect_name, "");
        if !self.ast.surface.cap_alias.contains_key(&self.insts[k].cap) {
            self.renamed.entry(orig.clone()).or_default().push(k);
            inner.insert(orig, k);
        }
        self.walk(body, &inner);
    }

    /// `with g = C { members } { body }`: an inline handler named as
    /// instance K, whose `g::m(...)` calls its members (effects §3.7).
    fn install_inline(&mut self, n: NodeId, g: String, env: &Env) {
        let NodeKind::WithExpr {
            handler_name,
            inline_members,
            body,
            ..
        } = self.ast.nodes[n].kind.clone()
        else {
            return;
        };
        let k = self.insts.len();
        let cap_q = crate::lower_effects::effect_qname(self.ast, &handler_name, "");
        let (cleaf, cns, _) = split_name(&cap_q, "");
        let cap_id = self
            .ast
            .find_ns(cns)
            .and_then(|t| t.effect_map.get(cleaf).copied());
        self.ast
            .surface
            .inst_caps
            .insert(g.clone(), cleaf.to_string());
        self.insts.push(super::Inst {
            name: g.clone(),
            cap: cap_q.clone(),
            orig: cap_q.clone(),
            pools: Default::default(),
        });
        let bindings = self.inline_pool_bindings(k, cap_id, &inline_members);
        let own: Env = Env::from([("Self".to_string(), k), (cap_q.clone(), k)]);
        if let Some(c) = cap_id {
            let c2 = self.own_cap(c, k, &own);
            self.insts[k].cap = c2.clone();
            if let NodeKind::WithExpr { handler_name, .. } = &mut self.ast.nodes[n].kind {
                *handler_name = c2;
            }
        }
        let mut members_env = env.clone();
        members_env.insert("Self".to_string(), k);
        for m in &inline_members {
            self.walk(m.body, &members_env);
            let pool = super::spec::storage(k, &m.name);
            self.show(pool, format!("{g}.{}", m.name));
        }
        let mut entry = Vec::new();
        for (member, value, t) in bindings {
            let global = super::spec::storage(k, &member);
            let t = self.subst(t, &own);
            let value = crate::clone::clone_tree(self.ast, value);
            entry.push(self.bind_pool(global, format!("{g}.{member}"), cap_q.clone(), t, value));
        }
        if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[body].kind {
            stmts.splice(0..0, entry);
        }
        let mut inner = env.clone();
        inner.insert(g, k);
        self.walk(body, &inner);
    }
}
