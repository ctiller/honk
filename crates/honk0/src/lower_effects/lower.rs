//! Static handler binding (effects §3.2, §3.4): each `with` becomes a block
//! declaring its operations as nested functions, an operation inside it a
//! call to one, and a call to a function performing a handled effect a call
//! to that function's copy for the handlers around the call, declared in the
//! innermost one's block.

use std::collections::HashMap;

use super::defaults::only_copies_run;
use super::handlers::op_function;
use super::rows::*;
use crate::ast::*;
use crate::clone::{children, clone_fn_mapped, clone_node};

/// The handlers around a point: each effect, and the `with` handling it.
type Env = Vec<(String, usize)>;

struct With {
    ops: HashMap<String, String>,
    /// Installed capability arguments, resolved in the operation's lexical environment.
    args: Vec<TypeId>,
    decls: Vec<NodeId>,
    /// Copies of nested functions, declared beside their originals (which
    /// may capture locals the region declares).
    beside: Vec<(FnId, NodeId)>,
    owner: Option<FnId>,
}

/// A function this pass made: its row, the functions it copies (which a
/// copy for other handlers copies again), and whether its effects are
/// bound where it is declared (a handler operation's, §3.4).
struct Made {
    row: Row,
    fns: Vec<FnId>,
    bound: bool,
}

pub struct Lowerer<'a> {
    ast: &'a mut Ast,
    rows: &'a mut Rows,
    withs: Vec<With>,
    copies: HashMap<(String, Vec<(String, usize)>), String>,
    made: HashMap<String, Made>,
    /// The function being lowered (for nested names), and the one owning
    /// the code (where a `with` declares its functions).
    ctx: Option<FnId>,
    owner: Option<FnId>,
    next: usize,
    locals: HashMap<Option<FnId>, super::rows::Locals>,
    /// The nested functions declared around here, with the handlers their
    /// declarations bound.
    declared: Vec<(String, Env)>,
    /// A nested function as written, before its declaration's handlers were
    /// bound into its body: copies for later handlers start from it.
    pristine: HashMap<FnId, FnId>,
    /// Such a function's row before the handlers around it were removed.
    pristine_rows: HashMap<FnId, Row>,
    /// The functions by name, for is_local.
    named: super::rows::FnNames,
}

fn mangle(s: &str) -> String {
    s.replace("::", "_")
}

/// The innermost `with` around a point handling effect `e`: the latest
/// installed, since withs are numbered as they are entered.
fn innermost(env: &Env, e: &str) -> Option<usize> {
    env.iter().filter(|(h, _)| h == e).map(|&(_, w)| w).max()
}

impl<'a> Lowerer<'a> {
    pub fn new(ast: &'a mut Ast, rows: &'a mut Rows) -> Self {
        Lowerer {
            ast,
            rows,
            withs: Vec::new(),
            copies: HashMap::new(),
            made: HashMap::new(),
            ctx: None,
            owner: None,
            next: 0,
            locals: HashMap::new(),
            declared: Vec::new(),
            pristine: HashMap::new(),
            pristine_rows: HashMap::new(),
            named: Default::default(),
        }
    }

    pub fn run(&mut self) {
        let n = self.ast.functions.len();
        for f in 0..n {
            let sf = &self.ast.functions[f];
            // Only its copies run, each lowered from its body as written.
            if sf.is_nested || sf.is_extern || only_copies_run(self.ast, self.rows, f) {
                continue;
            }
            if let Some(b) = sf.body {
                self.ctx = Some(f);
                self.owner = Some(f);
                self.declared.clear();
                self.walk(b, &Vec::new());
            }
        }
        self.ctx = None;
        self.owner = None;
        for g in self.ast.globals.clone() {
            self.walk(g, &Vec::new());
        }
    }

    /// What a call's callee names, from here, the functions made by this
    /// pass included.
    fn callee(&self, name: &str, ns: &str) -> (Callee, Option<&Made>) {
        if ns.is_empty()
            && let Some(m) = self.made.get(name)
        {
            return (Callee::Fns(m.fns.clone()), Some(m));
        }
        (self.rows.resolve(self.ast, self.ctx, name, ns), None)
    }

    /// The copy of functions `fns` (named `name`) for the handlers in `env`
    /// that they perform, or None when they perform none of them.
    fn copy_for(&mut self, name: &str, ns: &str, env: &Env) -> Option<String> {
        if env.is_empty() {
            return None;
        }
        let (callee, made) = self.callee(name, ns);
        let Callee::Fns(fns) = callee else {
            return None;
        };
        let row = match made {
            Some(m) if m.bound => return None,
            Some(m) => m.row.clone(),
            None => {
                let mut r = self.rows.row_of(&fns);
                for f in &fns {
                    if let Some(p) = self.pristine_rows.get(f) {
                        r.extend(p.iter().map(|(k, v)| (k.clone(), v.clone())));
                    }
                }
                r
            }
        };
        // A nested function's declaration already bound the handlers around
        // it; only those installed since need a copy.
        // A copy made earlier and declared here again (in a copy of the
        // function that declares it) is bound by that declaration too.
        let bound: Env = match made {
            None if fns.iter().all(|&f| self.ast.functions[f].is_nested) => {
                let leaf = split_name(name, ns).0;
                let d = self.declared.iter().rev().find(|(n, _)| n == leaf);
                d.map(|(_, e)| e.clone()).unwrap_or_default()
            }
            Some(_) => {
                let d = self.declared.iter().rev().find(|(n, _)| n == name);
                d.map(|(_, e)| e.clone()).unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let sub: Env = env
            .iter()
            .filter(|h| row.contains_key(&h.0) && !bound.contains(h))
            .cloned()
            .collect();
        if sub.is_empty() {
            return None;
        }
        let key_name = match made {
            Some(_) => name.to_string(),
            // (The overload set, however the call spells it: `tc::f` and
            // `f` in namespace tc share their copies.)
            None => format!("#{fns:?}"),
        };
        let key = (key_name, sub.clone());
        if let Some(c) = self.copies.get(&key) {
            return Some(c.clone());
        }
        let leaf = split_name(name, ns).0.to_string();
        self.next += 1;
        let copy = format!("{leaf}__with{}", self.next);
        self.copies.insert(key, copy.clone());
        let mut row = row;
        row.retain(|e, _| !sub.iter().any(|(s, _)| s == e));
        let at = sub.iter().map(|&(_, w)| w).max().unwrap();
        let owner = self.withs[at].owner;
        let mut made_fns = Vec::new();
        let mut walk_env = sub.clone();
        for &f in &fns {
            let src = match self.pristine.get(&f) {
                Some(&p) => {
                    walk_env = sub.clone();
                    walk_env.extend(
                        bound
                            .iter()
                            .filter(|b| !sub.iter().any(|s| s.0 == b.0))
                            .cloned(),
                    );
                    p
                }
                None => f,
            };
            let line = self.ast.functions[f].line;
            let (copied, c, copies) = clone_fn_mapped(self.ast, src, line);
            self.rows.copy_rows(&copies);
            let orig = self.ast.functions[f].name.clone();
            let sf = &mut self.ast.functions[c];
            sf.name = copy.clone();
            sf.ns = String::new();
            sf.qname = copy.clone();
            sf.is_nested = true;
            sf.is_pub = false;
            sf.is_export = false;
            sf.is_thread = false;
            sf.outer = owner;
            sf.has_effect_row = false;
            sf.effects.clear();
            sf.specs.clear();
            sf.handled_original = Some(f);
            if let Some(b) = sf.body {
                retarget_returns(self.ast, b, &orig, &copy);
            }
            self.rows.register_copies(self.ast, &copies);
            if self.ast.functions[f].is_nested {
                self.withs[at].beside.push((f, copied));
            } else {
                self.withs[at].decls.push(copied);
            }
            made_fns.push(c);
        }
        self.made.insert(
            copy.clone(),
            Made {
                row,
                fns: made_fns.clone(),
                bound: false,
            },
        );
        let saved = (self.ctx, self.owner);
        let depth = self.declared.len();
        for &c in &made_fns {
            self.ctx = Some(c);
            self.owner = Some(c);
            if let Some(b) = self.ast.functions[c].body {
                self.walk(b, &walk_env);
            }
            self.declared.truncate(depth);
        }
        (self.ctx, self.owner) = saved;
        Some(copy)
    }

    /// Whether `name` is a local, parameter or generic here, not a function.
    /// The locals of the function being walked (`owner`, a copy's own when
    /// walking a copy, whose `ctx` may be its caller's) count as well as
    /// those of `ctx`.
    fn is_local(&mut self, name: &str, at: crate::diag::Line) -> bool {
        // A qualified name (`tc::depth`) never names a local.
        let (leaf, _, qualified) = split_name(name, "");
        if qualified {
            return false;
        }
        let ast = &*self.ast;
        let named = Some(self.named.named(ast, leaf));
        [self.ctx, self.owner].into_iter().any(|c| {
            let l = self
                .locals
                .entry(c)
                .or_insert_with(|| super::rows::local_positions_of(ast, c));
            super::rows::bound_before_among(ast, c, l, leaf, at, named)
        })
    }

    fn walk(&mut self, n: NodeId, env: &Env) {
        match &self.ast.nodes[n].kind {
            NodeKind::WithExpr { .. } => return self.lower_with(n, env),
            NodeKind::FnDecl(f) => {
                let f = *f;
                let name = self.ast.functions[f].name.clone();
                let made = self.made.contains_key(&name);
                self.declared.push((name, env.clone()));
                if !made && !env.is_empty() && !self.pristine.contains_key(&f) {
                    if let Some(r) = self.rows.rows.get(f) {
                        self.pristine_rows.insert(f, r.clone());
                    }
                    let line = self.ast.functions[f].line;
                    let (_, c, copies) = clone_fn_mapped(self.ast, f, line);
                    self.rows.copy_rows(&copies);
                    self.pristine.insert(f, c);
                }
                if let Some(b) = self.ast.functions[f].body {
                    let depth = self.declared.len();
                    let saved = (self.ctx, self.owner);
                    if f < self.rows.rows.len() {
                        self.ctx = Some(f);
                    }
                    self.owner = Some(f);
                    self.walk(b, env);
                    self.declared.truncate(depth);
                    (self.ctx, self.owner) = saved;
                    if let Some(r) = self.rows.rows.get_mut(f) {
                        r.retain(|e, _| !env.iter().any(|(h, _)| h == e));
                    }
                }
                return;
            }
            NodeKind::Call { .. } => self.lower_call(n, env),
            NodeKind::StructLit { .. } => self.spell_field_defaults(n, env),
            _ => {}
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.walk(c, env);
        }
    }

    /// Writes out the defaults of a call's omitted arguments, which are
    /// evaluated at the call, so the handlers around it handle them.
    fn spell_defaults(&mut self, n: NodeId, env: &Env) {
        let at = self.ast.nodes[n].line;
        let NodeKind::Call {
            callee,
            args,
            trailing: None,
            ..
        } = self.ast.nodes[n].kind.clone()
        else {
            return;
        };
        let NodeKind::Ident { name, ns } = self.ast.nodes[callee].kind.clone() else {
            return;
        };
        if env.is_empty() || self.is_local(&name, at) {
            return;
        }
        let (Callee::Fns(fns), None) = self.callee(&name, &ns) else {
            return;
        };
        let [f] = fns[..] else {
            return;
        };
        let defaults: Vec<NodeId> = self.ast.functions[f]
            .params
            .iter()
            .skip(args.len())
            .map_while(|p| p.default_val)
            .collect();
        if defaults.is_empty() || args.len() + defaults.len() != self.ast.functions[f].params.len()
        {
            return;
        }
        let mut args = args;
        for d in defaults {
            let c = clone_node(self.ast, d, &mut None);
            self.ast.surface.spelled_defaults.push((c, n));
            args.push(c);
        }
        if let NodeKind::Call { args: a, .. } = &mut self.ast.nodes[n].kind {
            *a = args;
        }
    }

    /// Writes out the calling defaults of a literal's omitted fields, which
    /// are evaluated at the literal, so the handlers around it handle them.
    fn spell_field_defaults(&mut self, n: NodeId, env: &Env) {
        let NodeKind::StructLit { ty, inits, .. } = self.ast.nodes[n].kind.clone() else {
            return;
        };
        let TypeKind::Struct { st, args, .. } = &self.ast.types[ty].kind else {
            return;
        };
        let st = *st;
        if env.is_empty() || inits.iter().any(|fi| fi.name.is_empty()) {
            return;
        }
        // A generic struct's default is spelled here only if it does not
        // name a type parameter, which only the struct's instance binds.
        let generic = !args.is_empty();
        let tparams = self.ast.structs[st].generics.clone();
        let mut add = Vec::new();
        for f in &self.ast.structs[st].fields {
            if let Some(d) = f.default_val
                && !f.is_pad
                && !inits.iter().any(|fi| fi.name == f.name)
                && calls_something(self.ast, d)
                && (!generic || !names_any(self.ast, d, &tparams))
            {
                add.push((f.name.clone(), d));
            }
        }
        for (name, d) in add {
            let val = clone_node(self.ast, d, &mut None);
            if let NodeKind::StructLit { inits, .. } = &mut self.ast.nodes[n].kind {
                inits.push(FieldInit::new(name, val));
            }
        }
    }

    fn lower_call(&mut self, n: NodeId, env: &Env) {
        // Fixed here: lowering a callee's copy walks other bodies.
        let at = self.ast.nodes[n].line;
        self.spell_defaults(n, env);
        let NodeKind::Call { callee, args, .. } = self.ast.nodes[n].kind.clone() else {
            return;
        };
        let mut spawn = false;
        let method_format =
            matches!(&self.ast.nodes[callee].kind, NodeKind::Dot { name, .. } if name == "format");
        let render = method_format
            || match self.ast.nodes[callee].kind.clone() {
                NodeKind::Ident { name, ns } => {
                    ns.is_empty()
                        && matches!(name.as_str(), "print" | "str" | "format")
                        && !self.is_local(&name, at)
                        && !self.rows.nested_here(self.ast, self.ctx, &name)
                }
                _ => false,
            };
        // A call of `format` renders through the builtin, which finds the
        // overloads (and their copies) itself.
        let builtin_format = render
            && matches!(&self.ast.nodes[callee].kind, NodeKind::Ident { name, .. } if name == "format");
        if render
            && !env.is_empty()
            && let Some(c) = self.copy_for("format", "", env)
            && let Some(m) = self.made.get(&c)
        {
            let fns = m.fns.clone();
            if let Some(o) = self.owner {
                self.ast.surface.render_copies_in.insert(o, fns.clone());
            }
            self.ast.surface.render_copies.insert(n, fns);
        }
        match self.ast.nodes[callee].kind.clone() {
            NodeKind::Ident { name, ns } if builtin_format && name == "format" && ns.is_empty() => {
            }
            NodeKind::Ident { name, ns } => match self.callee(&name, &ns).0 {
                Callee::Thread(b) => spawn = b.starts_with("thread_spawn"),
                Callee::Op(e, op) => self.bind_op(callee, &e, &op, env),
                Callee::Print if !self.is_local("print", at) => {
                    if let Some(w) = innermost(env, "Stdio")
                        && let Some(target) = self.withs[w].ops.get("write_out")
                    {
                        let target = target.clone();
                        super::defaults::print_to(self.ast, n, &target);
                    }
                }
                Callee::Fns(_) => {
                    if !env.is_empty()
                        && !self.is_local(&name, at)
                        && let Some(c) = self.copy_for(&name, &ns, env)
                    {
                        self.ast.nodes[callee].kind = NodeKind::Ident {
                            name: c,
                            ns: String::new(),
                        };
                    }
                }
                _ => {}
            },
            NodeKind::Dot {
                obj,
                name,
                incomplete,
                ..
            } => {
                if method_format {
                } else if let Some(c) = self.copy_for(&name, "", env) {
                    self.ast.nodes[callee].kind = NodeKind::Dot {
                        obj,
                        name: c,
                        ns: String::new(),
                        incomplete,
                    };
                }
            }
            _ => {}
        }
        for (i, a) in args.into_iter().enumerate() {
            if env.is_empty() {
                break;
            }
            if spawn && i == 0 {
                continue;
            }
            if let NodeKind::Ident { name, ns } = self.ast.nodes[a].kind.clone()
                && !self.is_local(&name, at)
                && let Some(c) = self.copy_for(&name, &ns, env)
            {
                self.ast.nodes[a].kind = NodeKind::Ident {
                    name: c,
                    ns: String::new(),
                };
            }
        }
    }

    /// A member call `C::op` binds to the innermost `with` of `C` having
    /// it; of a generic capability, each instantiation around it is a
    /// candidate its arguments rank (effects §3.1).
    fn bind_op(&mut self, callee: NodeId, e: &str, op: &str, env: &Env) {
        // (with, operation), innermost first.
        let mut names: Vec<(usize, String)> = env
            .iter()
            .filter(|(h, _)| h == e)
            .filter_map(|&(_, w)| Some((w, self.withs[w].ops.get(op)?.clone())))
            .collect();
        names.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
        let Some((_, first)) = names.first().cloned() else {
            return;
        };
        if let NodeKind::Ident { name, .. } = &self.ast.nodes[callee].kind {
            self.ast
                .surface
                .written_callee
                .entry(callee)
                .or_insert_with(|| name.clone());
        }
        self.ast.nodes[callee].kind = NodeKind::Ident {
            name: first.clone(),
            ns: String::new(),
        };
        let candidates = names
            .into_iter()
            .map(|(w, name)| crate::ast::surface::CapabilityOp {
                name,
                effect: e.to_string(),
                args: self.withs[w].args.clone(),
            })
            .collect();
        self.ast.surface.bare_ops.insert(callee, candidates);
    }

    fn lower_with(&mut self, n: NodeId, env: &Env) {
        let NodeKind::WithExpr {
            handler_name,
            handler_args,
            inline_tyargs,
            inline_members,
            is_inline,
            body,
        } = self.ast.nodes[n].kind.clone()
        else {
            return;
        };
        let line = self.ast.nodes[n].line;
        let Some(effect) = with_effect(self.ast, n) else {
            return;
        };
        let mut stmts = Vec::new();
        let (members, tyargs) = match named_handler(self.ast, &handler_name).filter(|_| !is_inline)
        {
            Some(h) => {
                let hd = self.ast.handlers[h].clone();
                for (p, &a) in hd.params.iter().zip(handler_args.iter()) {
                    self.walk(a, env);
                    let decl = NodeKind::VarDecl {
                        is_var: p.is_var,
                        is_const: false,
                        is_global: false,
                        is_pub: false,
                        by_ref: false,
                        results: false,
                        names: vec![p.name.clone()],
                        ns: String::new(),
                        ty: p.ty,
                        inits: vec![a],
                        doc: String::new(),
                    };
                    let direct =
                        super::excl_touch::direct_storage_member(self.ast, &hd.members, &p.name);
                    let shown =
                        self.ast
                            .surface
                            .with_instances
                            .get(&n)
                            .map(|g| format!("{g}.{}", direct.as_deref().unwrap_or(&p.name)))
                            .or_else(|| {
                                let member = direct.as_deref()?;
                                let cap =
                                    self.ast
                                        .surface
                                        .cap_alias
                                        .get(&effect)
                                        .or_else(|| {
                                            self.ast.surface.display.iter().find_map(
                                                |(from, to)| (from == &effect).then_some(to),
                                            )
                                        })
                                        .unwrap_or(&effect);
                                let (leaf, _, _) = super::split_name(cap, "");
                                Some(format!("{leaf}.{member}"))
                            });
                    if let Some(shown) = shown {
                        self.ast
                            .surface
                            .local_display
                            .insert((line, p.name.clone()), shown);
                    }
                    self.ast
                        .surface
                        .handler_params
                        .insert((line, p.name.clone()));
                    stmts.push(self.ast.new_node(decl, line));
                }
                let mut members = hd.members;
                let eff = self.rows.effects.get(&effect).copied();
                super::excl_touch::touch_own_storage(self.ast, eff, &hd.params, &mut members);
                (members, hd.effect_args)
            }
            None => (inline_members, inline_tyargs),
        };
        let idx = self.withs.len();
        self.withs.push(With {
            ops: HashMap::new(),
            args: tyargs.clone(),
            decls: Vec::new(),
            beside: Vec::new(),
            owner: self.owner,
        });
        let eff = self.rows.effects.get(&effect).copied();
        let unwinds = members.iter().any(|m| {
            super::exits::has_exit(self.ast, m.body, crate::parser::capability::EXIT_UNWIND)
        });
        self.next += 1;
        let region = if unwinds {
            format!("__region_{}", self.next)
        } else {
            String::new()
        };
        if unwinds && super::exits::literal_region(self.ast, &members, body) {
            self.ast.surface.lit_regions.insert(region.clone());
        }
        for m in &members {
            self.next += 1;
            let name = format!("__honk_op_{}_{}_{}", mangle(&effect), m.name, self.next);
            if let Some(g) = self.ast.surface.with_instances.get(&n).cloned() {
                let shown = format!("{g}::{}", m.name);
                self.ast.surface.display.push((name.clone(), shown));
            }
            let f = op_function(self.ast, eff, &tyargs, m, name.clone(), false, &region);
            self.ast.functions[f].outer = self.owner;
            if self.ast.functions[f].checkfree {
                let (cap, _, _) = crate::ast::split_name(&effect, "");
                let shown = format!(
                    "{}'s body for {cap}::{}",
                    split_name(&handler_name, "").0,
                    m.name
                );
                self.ast
                    .surface
                    .checkfree_bodies
                    .insert(name.clone(), shown);
            }
            self.withs[idx].ops.insert(m.name.clone(), name.clone());
            let made = Made {
                row: Row::new(),
                fns: vec![f],
                bound: true,
            };
            self.made.insert(name, made);
            let decl = self.ast.new_node(NodeKind::FnDecl(f), line);
            stmts.push(decl);
            // An operation's own operations are handled outside this with (§3.4).
            if let Some(b) = self.ast.functions[f].body {
                let saved = self.owner;
                self.owner = Some(f);
                self.walk(b, env);
                self.owner = saved;
            }
        }
        let es = with_effects(self.ast, n);
        // Shadowing depends on substituted types and is settled by member lookup.
        let mut inner = env.clone();
        inner.extend(es.into_iter().map(|e| (e, idx)));
        self.walk(body, &inner);
        stmts.append(&mut self.withs[idx].decls);
        let beside = std::mem::take(&mut self.withs[idx].beside);
        super::placement::place_copies(self.ast, body, &mut stmts, beside);
        if unwinds {
            let call = super::handlers::region_function(self.ast, &region, body, self.owner, line);
            stmts.push(call.0);
            self.ast.nodes[n].kind = NodeKind::Block {
                stmts,
                tail: Some(call.1),
                broken_at: -1,
            };
            return;
        }
        let (mut body_stmts, tail) = match &self.ast.nodes[body].kind {
            NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
            _ => (vec![body], None),
        };
        stmts.append(&mut body_stmts);
        self.ast.nodes[n].kind = NodeKind::Block {
            stmts,
            tail,
            broken_at: -1,
        };
    }
}

/// `return v from orig` inside a copy returns from the copy.
pub fn retarget_returns(ast: &mut Ast, n: NodeId, orig: &str, copy: &str) {
    if let NodeKind::Return { from, ns, .. } = &mut ast.nodes[n].kind
        && from == orig
    {
        *from = copy.to_string();
        ns.clear();
    }
    if let NodeKind::FnDecl(f) = ast.nodes[n].kind {
        if let Some(b) = ast.functions[f].body {
            retarget_returns(ast, b, orig, copy);
        }
        return;
    }
    let mut kids = Vec::new();
    children(ast, n, |c| kids.push(c));
    for c in kids {
        retarget_returns(ast, c, orig, copy);
    }
}

/// Whether the expression at `n` calls anything.
fn calls_something(ast: &Ast, n: NodeId) -> bool {
    let mut found = matches!(ast.nodes[n].kind, NodeKind::Call { .. });
    children(ast, n, |c| found = found || calls_something(ast, c));
    found
}

/// Whether `n` names any of the type parameters `names`: as an
/// identifier or a callee's qualifier, or in a type it writes.
fn names_any(ast: &Ast, n: NodeId, names: &[GenericParam]) -> bool {
    let mentions = |t: TypeId| super::handlers::mentions(ast, t, names);
    let hit = match &ast.nodes[n].kind {
        NodeKind::Ident { name, .. } => {
            let first = name.split("::").next().unwrap_or(name);
            names.iter().any(|g| g.name == first)
        }
        NodeKind::AsCast { ty, .. } | NodeKind::StructLit { ty, .. } => mentions(*ty),
        NodeKind::Call { tyargs, .. } => tyargs.iter().any(|&t| mentions(t)),
        _ => false,
    };
    let mut found = hit;
    children(ast, n, |c| found |= names_any(ast, c, names));
    found
}
