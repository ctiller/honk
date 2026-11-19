//! Nested functions keep their lexical captures while pool uses follow the call.
use std::collections::HashMap;

use super::{Ctx, Env};
use crate::ast::*;
use crate::clone::{clone_fn, origin_of};

type Bindings = HashMap<FnId, FnId>;
type EnvironmentKey = Vec<(String, usize)>;

#[derive(Clone)]
struct Declaration {
    template: FnId,
    node: NodeId,
    env: Env,
    bindings: Bindings,
    walked: bool,
}

#[derive(Default)]
pub(super) struct NestedFunctions {
    pub bindings: Bindings,
    declarations: HashMap<FnId, Declaration>,
    copies: HashMap<(Vec<FnId>, EnvironmentKey), String>,
    beside: HashMap<NodeId, Vec<NodeId>>,
    templates: Vec<FnId>,
}

impl Ctx<'_> {
    fn source_function(&self, f: FnId) -> FnId {
        self.ast
            .surface
            .function_sources
            .get(&f)
            .copied()
            .unwrap_or(f)
    }

    /// A captured capability parameter still names the same capability; its
    /// active installation is supplied by the call, including under a new alias.
    fn rebase_pools(&self, declaration: &Env, caller: &Env) -> Env {
        let mut active: HashMap<String, usize> = HashMap::new();
        for &k in caller.values() {
            active
                .entry(self.insts[k].orig.clone())
                .and_modify(|old| *old = (*old).max(k))
                .or_insert(k);
        }
        let mut env = declaration.clone();
        for k in env.values_mut() {
            if let Some(&inner) = active.get(&self.insts[*k].orig) {
                *k = inner;
            }
        }
        env.extend(active);
        env
    }

    pub fn walk_nested_block(&mut self, stmts: &[NodeId], tail: Option<NodeId>, env: &Env) {
        let saved = self.nested.bindings.clone();
        // Source lookup has already handled lexical shadowing. Predeclare the
        // actual copies here so forward calls and mutual recursion find them.
        for &n in stmts {
            if let NodeKind::FnDecl(f) = self.ast.nodes[n].kind {
                let source = self.source_function(f);
                self.nested.bindings.insert(source, f);
            }
        }
        for &n in stmts {
            if let NodeKind::FnDecl(f) = self.ast.nodes[n].kind
                && !self.nested.declarations.contains_key(&f)
            {
                let first = self.ast.functions.len();
                let (_, template) = clone_fn(self.ast, f, self.ast.nodes[n].line);
                self.nested
                    .templates
                    .extend(first..self.ast.functions.len());
                let declaration = Declaration {
                    template,
                    node: n,
                    env: self.rebase_pools(env, env),
                    bindings: self.nested.bindings.clone(),
                    walked: false,
                };
                self.nested.declarations.insert(f, declaration);
            }
        }
        for &n in stmts {
            self.walk(n, env);
        }
        if let Some(n) = tail {
            self.walk(n, env);
        }
        self.nested.bindings = saved;
    }

    pub fn walk_nested_declaration(&mut self, f: FnId, env: &Env) {
        let declaration = self.nested.declarations.get(&f).cloned();
        let saved = self.nested.bindings.clone();
        let env = if let Some(d) = declaration {
            if d.walked {
                return;
            }
            self.nested.declarations.get_mut(&f).unwrap().walked = true;
            self.nested.bindings = d.bindings;
            d.env
        } else {
            env.clone()
        };
        self.fn_types(f, &env);
        if let Some(b) = self.ast.functions[f].body {
            self.walk(b, &env);
        }
        self.nested.bindings = saved;
    }

    pub fn bind_nested(&mut self, n: NodeId, caller: &Env) {
        let Some(sources) = self
            .ast
            .surface
            .local_functions
            .get(&origin_of(self.ast, n))
            .cloned()
        else {
            return;
        };
        let functions: Vec<FnId> = sources
            .iter()
            .filter_map(|f| self.nested.bindings.get(f).copied())
            .collect();
        if functions.len() != sources.len() || functions.is_empty() {
            return;
        }
        let Some(first) = self.nested.declarations.get(&functions[0]) else {
            return;
        };
        let env = self.rebase_pools(&first.env, caller);
        if env == first.env {
            return;
        }
        let mut entries: EnvironmentKey = env.iter().map(|(n, &k)| (n.clone(), k)).collect();
        entries.sort();
        let key = (functions.clone(), entries);
        let name = if let Some(name) = self.nested.copies.get(&key) {
            name.clone()
        } else {
            let original = self.ast.functions[functions[0]].name.clone();
            let name = format!("{original}__pool{}", self.nested.copies.len());
            self.show(name.clone(), original);
            self.nested.copies.insert(key, name.clone());
            let saved = self.nested.bindings.clone();
            for f in functions {
                let d = self.nested.declarations[&f].clone();
                let line = self.ast.functions[f].line;
                let (node, copy) = clone_fn(self.ast, d.template, line);
                let sf = &mut self.ast.functions[copy];
                let old_name = sf.name.clone();
                sf.name = name.clone();
                sf.qname = Ast::qualified_name(&sf.ns, &name);
                sf.handled_original = Some(f);
                self.nested.beside.entry(d.node).or_default().push(node);
                self.nested.bindings = d.bindings;
                self.fn_types(copy, &env);
                if let Some(body) = self.ast.functions[copy].body {
                    crate::lower_effects::retarget_returns(self.ast, body, &old_name, &name);
                    self.walk(body, &env);
                }
            }
            self.nested.bindings = saved;
            name
        };
        if let NodeKind::Ident { name: target, .. } = &mut self.ast.nodes[n].kind {
            *target = name;
        }
    }

    pub fn attach_nested_copies(&mut self) {
        // Templates are private snapshots, not declarations or overloads that
        // the subsequent row analysis may resolve by their original names.
        for &f in &self.nested.templates {
            let sf = &mut self.ast.functions[f];
            sf.name = format!("__pool_template{f}");
            sf.qname = Ast::qualified_name(&sf.ns, &sf.name);
            sf.body = None;
            sf.effects.clear();
            sf.has_effect_row = false;
            sf.broken = true;
            sf.broken_sig = true;
        }
        for n in 0..self.ast.nodes.len() {
            if let NodeKind::Block { stmts, .. } = &mut self.ast.nodes[n].kind {
                let mut out = Vec::new();
                for &s in stmts.iter() {
                    if let Some(copies) = self.nested.beside.get(&s) {
                        out.extend(copies);
                    }
                    out.push(s);
                }
                *stmts = out;
            }
        }
    }
}
