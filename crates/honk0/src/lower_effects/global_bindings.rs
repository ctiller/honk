//! Preserve value and lexical function bindings before handlers relocate bodies.
use crate::ast::*;

#[derive(Default)]
struct Binder {
    locals: Vec<(String, Vec<FnId>)>,
}

impl Binder {
    fn hide(&mut self, name: &str) {
        if !name.is_empty() {
            self.locals.push((name.to_string(), Vec::new()));
        }
    }

    fn binding(&self, name: &str) -> Option<&Vec<FnId>> {
        self.locals.iter().rev().find(|b| b.0 == name).map(|b| &b.1)
    }

    /// Overloads in one block segment; a value binding starts a new segment.
    fn bind_declaration(&mut self, ast: &Ast, stmts: &[NodeId], i: usize) {
        let Some(name) = Self::declaration(ast, stmts[i]) else {
            return;
        };
        if !matches!(ast.nodes[stmts[i]].kind, NodeKind::FnDecl(_)) {
            self.hide(&name);
            return;
        }
        let boundary = |n: NodeId| matches!(&ast.nodes[n].kind, NodeKind::VarDecl { names, .. } if names.contains(&name));
        let start = stmts[..i]
            .iter()
            .rposition(|&n| boundary(n))
            .map_or(0, |p| p + 1);
        let end = stmts[i + 1..]
            .iter()
            .position(|&n| boundary(n))
            .map_or(stmts.len(), |p| i + 1 + p);
        let fns = stmts[start..end]
            .iter()
            .filter_map(|&n| match ast.nodes[n].kind {
                NodeKind::FnDecl(f) if ast.functions[f].name == name => Some(f),
                _ => None,
            })
            .collect();
        self.locals.push((name, fns));
    }

    fn declaration(ast: &Ast, n: NodeId) -> Option<String> {
        match ast.nodes[n].kind {
            NodeKind::FnDecl(f) => Some(ast.functions[f].name.clone()),
            NodeKind::StructDecl(s) => Some(ast.structs[s].name.clone()),
            NodeKind::EnumDecl(e) => Some(ast.enums[e].name.clone()),
            NodeKind::AliasDecl(a) => Some(ast.aliases[a].name.clone()),
            NodeKind::EffectDecl(e) => Some(ast.effects[e].name.clone()),
            NodeKind::HandlerDecl(h) => Some(ast.handlers[h].name.clone()),
            _ => None,
        }
    }

    fn params(&mut self, ast: &mut Ast, params: &[Param]) {
        for p in params {
            if let Some(n) = p.default_val {
                self.walk(ast, n);
            }
            self.hide(&p.name);
        }
    }

    fn fields(&mut self, ast: &mut Ast, fields: &[Field]) {
        for f in fields {
            if let Some(n) = f.default_val {
                self.walk(ast, n);
            }
        }
    }

    fn arms(&mut self, ast: &mut Ast, arms: &[MatchArm]) {
        for arm in arms {
            if let Some(e) = arm.expansion {
                self.walk(ast, e);
                continue;
            }
            let base = self.locals.len();
            if let Some(p) = &arm.pat {
                for item in &p.items {
                    self.walk(ast, item.lo);
                    if let Some(hi) = item.hi {
                        self.walk(ast, hi);
                    }
                }
                self.hide(&p.binder);
            }
            if let Some(body) = arm.body {
                self.walk(ast, body);
            }
            self.locals.truncate(base);
        }
    }

    fn walk(&mut self, ast: &mut Ast, n: NodeId) {
        let base = self.locals.len();
        match ast.nodes[n].kind.clone() {
            NodeKind::Ident { name, ns } => {
                let qualified = split_name(&name, &ns).2;
                if !qualified && let Some(fns) = self.binding(&name).filter(|fns| !fns.is_empty()) {
                    ast.surface
                        .local_functions
                        .insert(crate::clone::origin_of(ast, n), fns.clone());
                }
                if (!qualified && name == "runtime_check" && self.binding(&name).is_some())
                    || (qualified && name.starts_with("std::") && self.binding("std").is_some())
                {
                    ast.surface
                        .runtime_check_shadows
                        .insert(crate::clone::origin_of(ast, n));
                }
                if (qualified || self.binding(&name).is_none())
                    && ast
                        .lookup_global_in(&name, &ns, ast.std_at(ast.nodes[n].line))
                        .is_some()
                {
                    ast.nodes[n].global_scope = true;
                }
            }
            NodeKind::Block { stmts, tail, .. } => {
                // A declaration is forward-visible unless a preceding value
                // binding delays it until its declaration (§11.1).
                for (i, &s) in stmts.iter().enumerate() {
                    if let Some(name) = Self::declaration(ast, s)
                        && !stmts[..i].iter().any(|&p| {
                            matches!(&ast.nodes[p].kind, NodeKind::VarDecl { names, .. }
                                if names.contains(&name))
                        })
                    {
                        self.bind_declaration(ast, &stmts, i);
                    }
                }
                for (i, &s) in stmts.iter().enumerate() {
                    self.bind_declaration(ast, &stmts, i);
                    self.walk(ast, s);
                    if let NodeKind::VarDecl { names, .. } = &ast.nodes[s].kind {
                        for name in names {
                            self.hide(name);
                        }
                    }
                }
                if let Some(t) = tail {
                    self.walk(ast, t);
                }
            }
            NodeKind::FnDecl(f) => {
                let sf = ast.functions[f].clone();
                if !sf.is_nested {
                    self.hide(&sf.name);
                }
                for g in &sf.generics {
                    self.hide(&g.name);
                }
                self.params(ast, &sf.params);
                for c in &sf.contracts {
                    self.walk(ast, c.expr);
                }
                if let Some(by) = sf.by_block {
                    self.walk(ast, by);
                }
                if let Some(body) = sf.body {
                    self.walk(ast, body);
                }
            }
            NodeKind::FunVal {
                params,
                explicit_params,
                body,
            } => {
                if !explicit_params {
                    self.hide("it");
                }
                self.params(ast, &params);
                self.walk(ast, body);
            }
            NodeKind::ForLoop {
                var,
                idx_var,
                iter,
                body,
                ..
            } => {
                self.walk(ast, iter);
                self.hide(&var);
                self.hide(&idx_var);
                self.walk(ast, body);
            }
            NodeKind::MatchExpr { scrutinee, arms } => {
                self.walk(ast, scrutinee);
                self.arms(ast, &arms);
            }
            NodeKind::ConstFor {
                names,
                constants,
                body,
                inits,
                arms,
                ..
            } => {
                for c in constants {
                    self.walk(ast, c);
                }
                for name in names {
                    self.hide(&name);
                }
                if let Some(b) = body {
                    self.walk(ast, b);
                }
                for f in inits {
                    self.walk(ast, f.val);
                }
                self.arms(ast, &arms);
            }
            NodeKind::HandlerDecl(h) => {
                let handler = ast.handlers[h].clone();
                for g in handler.generics {
                    self.hide(&g.name);
                }
                self.params(ast, &handler.params);
                for m in handler.members {
                    let member_base = self.locals.len();
                    self.params(ast, &m.params);
                    self.walk(ast, m.body);
                    self.locals.truncate(member_base);
                }
            }
            NodeKind::WithExpr {
                handler_args,
                inline_members,
                body,
                ..
            } => {
                for a in handler_args {
                    self.walk(ast, a);
                }
                for m in inline_members {
                    let member_base = self.locals.len();
                    self.params(ast, &m.params);
                    self.walk(ast, m.body);
                    self.locals.truncate(member_base);
                }
                self.walk(ast, body);
            }
            NodeKind::StructDecl(s) => {
                let st = ast.structs[s].clone();
                for g in st.generics {
                    self.hide(&g.name);
                }
                self.fields(ast, &st.fields);
            }
            NodeKind::EnumDecl(e) => {
                let en = ast.enums[e].clone();
                for g in en.generics {
                    self.hide(&g.name);
                }
                for v in en.variants {
                    self.fields(ast, &v.fields);
                }
            }
            _ => {
                let mut children = Vec::new();
                crate::clone::children(ast, n, |c| children.push(c));
                for c in children {
                    self.walk(ast, c);
                }
            }
        }
        self.locals.truncate(base);
    }
}

pub fn bind_globals(ast: &mut Ast) {
    let mut binder = Binder::default();
    for n in ast.topdecls.clone() {
        binder.walk(ast, n);
    }
}
