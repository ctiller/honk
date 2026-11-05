use crate::ast::*;

macro_rules! scoped {
    ($self:expr, $body:expr) => {{
        let b = $self.bindings.len();
        let r = $body;
        $self.bindings.truncate(b);
        r
    }};
}

struct Binding(String, usize, bool, bool);

#[derive(Default)]
pub struct ExpansionBinder {
    bindings: Vec<Binding>,
    next: usize,
}

impl ExpansionBinder {
    pub fn new() -> Self {
        Self::default()
    }

    fn find(&self, name: &str, is_ty: bool) -> Option<&Binding> {
        self.bindings
            .iter()
            .rev()
            .find(|b| b.0 == name && (!is_ty || b.3))
            .filter(|b| b.1 != 0)
    }

    fn hide(&mut self, name: &str, is_ty: bool) {
        if !name.is_empty() {
            self.bindings.push(Binding(name.into(), 0, false, is_ty));
        }
    }

    fn opt_node(&mut self, ast: &mut Ast, n: Option<NodeId>) {
        n.into_iter().for_each(|n| self.walk(ast, n));
    }

    fn opt_type(&mut self, ast: &mut Ast, t: Option<TypeId>) {
        t.into_iter().for_each(|t| self.walk_type(ast, t));
    }

    fn bind_use(&mut self, ast: &mut Ast, nid: NodeId, name: &str, acc_only: bool) {
        if let Some(b) = self.find(name, false).filter(|b| !acc_only || b.2) {
            ast.nodes[nid].expansion_binding = b.1;
        }
    }

    pub fn walk_type(&mut self, ast: &mut Ast, tid: TypeId) {
        if let Some(b) = match &ast.types[tid].kind {
            TypeKind::Unresolved { name, .. } | TypeKind::Generic { name, .. } => {
                self.find(name, true).map(|b| b.1)
            }
            _ => None,
        } {
            let t = &mut ast.types[tid];
            match &mut t.kind {
                TypeKind::Generic {
                    expansion_binding: eb,
                    ..
                } => *eb = b,
                TypeKind::Unresolved {
                    expansion_binding: eb,
                    ..
                } => {
                    *eb = b;
                    if let TypeKind::Unresolved {
                        name,
                        ns,
                        args,
                        varmode,
                        expansion_binding,
                        expansion_error,
                    } = std::mem::replace(&mut t.kind, TypeKind::Void)
                    {
                        t.kind = TypeKind::Generic {
                            name,
                            ns,
                            args,
                            varmode,
                            expansion_binding,
                            expansion_error,
                            opaque: false,
                        };
                    }
                }
                _ => {}
            }
        }
        match ast.types[tid].kind.clone() {
            TypeKind::Unresolved { args, .. }
            | TypeKind::Generic { args, .. }
            | TypeKind::Struct { args, .. }
            | TypeKind::Enum { args, .. } => args.into_iter().for_each(|a| self.walk_type(ast, a)),
            TypeKind::Array { sub, size_expr, .. } => {
                self.walk_type(ast, sub);
                self.opt_node(ast, size_expr);
            }
            TypeKind::Slice { sub }
            | TypeKind::Ref { sub, .. }
            | TypeKind::Variant { adt: sub, .. } => self.walk_type(ast, sub),
            TypeKind::Refined { base, pred } => {
                self.walk_type(ast, base);
                self.walk(ast, pred);
            }
            TypeKind::Fn { args, rets, .. } => args
                .into_iter()
                .chain(rets)
                .for_each(|t| self.walk_type(ast, t)),
            _ => {}
        }
    }

    fn walk_inits(&mut self, ast: &mut Ast, inits: &mut [FieldInit]) {
        for fi in inits {
            if let Some(b) = self.find(&fi.name, false).filter(|b| b.2) {
                fi.expansion_binding = b.1;
            }
            self.walk(ast, fi.val);
        }
    }

    fn walk_arms(&mut self, ast: &mut Ast, arms: &mut [MatchArm]) {
        for a in arms {
            if let Some(exp) = a.expansion {
                self.walk(ast, exp);
                continue;
            }
            if let Some(p) = &a.pat {
                for pi in &p.items {
                    self.walk(ast, pi.lo);
                    self.opt_node(ast, pi.hi);
                }
            }
            scoped!(self, {
                if let Some(p) = &a.pat {
                    self.hide(&p.binder, false);
                }
                self.opt_node(ast, a.body);
            });
        }
    }

    fn walk_function(&mut self, ast: &mut Ast, sf: &SFunction) {
        scoped!(self, {
            self.hide(&sf.name, false);
            for g in &sf.generics {
                self.hide(&g.name, true);
            }
            for g in &sf.generics {
                self.opt_type(ast, g.bound);
            }
            for p in &sf.params {
                self.hide(&p.name, false);
            }
            for p in &sf.params {
                self.opt_type(ast, p.ty);
                self.opt_node(ast, p.default_val);
            }
            sf.rets.iter().for_each(|&r| self.walk_type(ast, r));
            self.opt_node(ast, sf.body);
        });
    }

    fn walk_fields(&mut self, ast: &mut Ast, fields: &[Field]) {
        for f in fields {
            self.opt_type(ast, f.ty);
            self.opt_node(ast, f.default_val);
        }
    }

    fn hide_decl(&mut self, ast: &Ast, st: NodeId) {
        match &ast.nodes[st].kind {
            NodeKind::VarDecl { names, .. } => names.iter().for_each(|n| self.hide(n, false)),
            NodeKind::FnDecl(sf) => self.hide(&ast.functions[*sf].name.clone(), false),
            _ => {}
        }
    }

    pub fn walk(&mut self, ast: &mut Ast, nid: NodeId) {
        match ast.nodes[nid].kind.clone() {
            NodeKind::ConstFor {
                source,
                names,
                types,
                constants,
                body,
                mut inits,
                mut arms,
                ..
            } => {
                types.into_iter().for_each(|t| self.walk_type(ast, t));
                constants.into_iter().for_each(|c| self.walk(ast, c));
                scoped!(self, {
                    for (i, name) in names.into_iter().enumerate() {
                        self.next += 1;
                        ast.nodes[nid].bindings.push(self.next);
                        let is_acc = source == ExpansionSource::Fields && i == 1;
                        self.bindings.push(Binding(name, self.next, is_acc, true));
                    }
                    self.opt_node(ast, body);
                    self.walk_inits(ast, &mut inits);
                    self.walk_arms(ast, &mut arms);
                });
                if let NodeKind::ConstFor {
                    inits: ni,
                    arms: na,
                    ..
                } = &mut ast.nodes[nid].kind
                {
                    *ni = inits;
                    *na = arms;
                }
                return;
            }
            NodeKind::Block { stmts, tail, .. } => {
                scoped!(self, {
                    for st in stmts {
                        self.walk(ast, st);
                        self.hide_decl(ast, st);
                    }
                    self.opt_node(ast, tail);
                });
                return;
            }
            NodeKind::FnDecl(sf) => return self.walk_function(ast, &ast.functions[sf].clone()),
            NodeKind::FunVal {
                params,
                explicit_params,
                body,
            } => {
                scoped!(self, {
                    if !explicit_params {
                        self.hide("it", false);
                    }
                    for p in &params {
                        self.hide(&p.name, false);
                    }
                    for p in &params {
                        self.opt_type(ast, p.ty);
                    }
                    self.walk(ast, body);
                });
                return;
            }
            NodeKind::ForLoop {
                var,
                idx_var,
                var_type,
                idx_type,
                iter,
                body,
                ..
            } => {
                self.opt_type(ast, var_type);
                self.opt_type(ast, idx_type);
                self.walk(ast, iter);
                scoped!(self, {
                    self.hide(&var, false);
                    self.hide(&idx_var, false);
                    self.walk(ast, body);
                });
                return;
            }
            NodeKind::MatchExpr {
                scrutinee,
                mut arms,
            } => {
                self.walk(ast, scrutinee);
                self.walk_arms(ast, &mut arms);
                if let NodeKind::MatchExpr { arms: na, .. } = &mut ast.nodes[nid].kind {
                    *na = arms;
                }
                return;
            }
            NodeKind::StructLit { ty, mut inits, .. } => {
                self.walk_type(ast, ty);
                self.walk_inits(ast, &mut inits);
                if let NodeKind::StructLit { inits: ni, .. } = &mut ast.nodes[nid].kind {
                    *ni = inits;
                }
                return;
            }
            NodeKind::StructDecl(s) => {
                return self.walk_fields(ast, &ast.structs[s].fields.clone());
            }
            NodeKind::EnumDecl(e) => {
                for v in ast.enums[e].variants.clone() {
                    self.walk_fields(ast, &v.fields);
                }
                return;
            }
            NodeKind::AliasDecl(a) => return self.walk_type(ast, ast.aliases[a].ty),
            NodeKind::Ident { name, .. } => self.bind_use(ast, nid, &name, false),
            NodeKind::Dot { name, .. } => self.bind_use(ast, nid, &name, true),
            NodeKind::VarDecl { ty, .. } => self.opt_type(ast, ty),
            NodeKind::Call { tyargs, .. } => {
                tyargs.into_iter().for_each(|t| self.walk_type(ast, t))
            }
            NodeKind::AsCast { ty, .. } => self.walk_type(ast, ty),
            _ => {}
        }
        let mut chs = Vec::new();
        crate::clone::children(ast, nid, |c| chs.push(c));
        chs.into_iter().for_each(|c| self.walk(ast, c));
    }
}

pub fn bind_expansion_names(ast: &mut Ast) {
    let mut binder = ExpansionBinder::new();
    for n in ast.topdecls.clone() {
        binder.walk(ast, n);
    }
}
