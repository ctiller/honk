//! Effect rows (effects §3.1, §3.5): what each function performs and does
//! not handle, inferred over the call graph before typechecking, so calls are
//! resolved by name (an overload set performs what any of its members does).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::*;
use crate::clone::children;

/// An effect row: each effect's name, and how a diagnostic spells it.
pub type Row = BTreeMap<String, String>;

pub const FOREIGN: &str = "Foreign";
pub const THREAD: &str = "Thread";
pub const PLATFORM: [&str; 6] = ["Stdio", "Fs", "Env", "Process", "Clock", "Random"];
pub const THREAD_BUILTINS: [&str; 8] = [
    "thread_spawn",
    "thread_spawn_contained",
    "thread_wait",
    "qput",
    "qget",
    "qpoll",
    "qlimit",
    "hardware_threads",
];

/// The obvious kind of a value, for ruling overloads out before typechecking.
#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Int,
    Bool,
    Seq,
}

/// What a call's callee names.
pub enum Callee {
    /// An operation of a declared effect: the effect's qualified name and the operation.
    Op(String, String),
    Print,
    Thread(String),
    Fns(Vec<FnId>),
    None,
}

pub enum SiteKind {
    Effect(String, String),
    Calls(Vec<FnId>),
}

/// A place in a function that performs effects: an operation, a builtin, a
/// call, or a function value passed as an argument (effects §3.4).
pub struct Site {
    pub node: NodeId,
    pub handled: Vec<String>,
    pub kind: SiteKind,
    pub what: String,
}

pub struct Rows {
    pub effects: HashMap<String, EffectId>,
    pub rows: Vec<Row>,
    pub sites: Vec<Vec<Site>>,
    pub global_sites: Vec<Site>,
    nested: HashMap<String, Vec<FnId>>,
    /// The capabilities with defaults (effects §3.6).
    pub defaulted: HashSet<String>,
}

pub fn effect_qname(ast: &Ast, name: &str, ns: &str) -> String {
    let (leaf, q_ns, _) = split_name(name, ns);
    let q = Ast::qualified_name(q_ns, leaf);
    if !q_ns.is_empty() && !ast.effects.iter().any(|e| e.qname == q) {
        return leaf.to_string();
    }
    q
}

/// The effect a `with` handles (a named handler's, or an inline one's).
pub fn with_effect(ast: &Ast, n: NodeId) -> Option<String> {
    let NodeKind::WithExpr {
        handler_name,
        is_inline,
        ..
    } = &ast.nodes[n].kind
    else {
        return None;
    };
    if !is_inline && let Some(h) = named_handler(ast, handler_name) {
        let e = &ast.handlers[h];
        return Some(effect_qname(ast, &e.effect_name, ""));
    }
    Some(effect_qname(ast, handler_name, ""))
}

/// Every effect a `with` handles: its own, and for an instance's own
/// capability `C__iK` also `C`, as bare `C::m` calls reach it.
pub fn with_effects(ast: &Ast, n: NodeId) -> Vec<String> {
    let Some(e) = with_effect(ast, n) else {
        return Vec::new();
    };
    let alias = ast.surface.cap_alias.get(&e).cloned();
    std::iter::once(e).chain(alias).collect()
}

pub fn named_handler(ast: &Ast, name: &str) -> Option<HandlerId> {
    let (leaf, ns, _) = split_name(name, "");
    ast.find_ns(ns)?.handler_map.get(leaf).copied()
}

impl Rows {
    /// Body copies retain their source rows, including nested declarations.
    pub fn copy_rows(&mut self, copies: &HashMap<FnId, FnId>) {
        for (&source, &copy) in copies {
            let row = self.rows.get(source).cloned().unwrap_or_default();
            self.rows
                .resize_with(self.rows.len().max(copy + 1), Row::new);
            self.rows[copy] = row;
        }
    }

    /// Resolve nested calls in a copied body against its own declarations.
    pub fn register_copies(&mut self, ast: &Ast, copies: &HashMap<FnId, FnId>) {
        let mut functions: Vec<FnId> = copies.values().copied().collect();
        functions.sort_unstable();
        for f in functions {
            let sf = &ast.functions[f];
            if sf.is_nested {
                self.nested.entry(sf.name.clone()).or_default().push(f);
            }
        }
    }

    pub fn new(ast: &Ast) -> Self {
        let effects = (0..ast.effects.len())
            .map(|e| (ast.effects[e].qname.clone(), e))
            .collect();
        let mut nested: HashMap<String, Vec<FnId>> = HashMap::new();
        for (f, sf) in ast.functions.iter().enumerate() {
            if sf.is_nested {
                nested.entry(sf.name.clone()).or_default().push(f);
            }
        }
        let defaulted = ast
            .handlers
            .iter()
            .filter(|h| h.is_default)
            .map(|h| effect_qname(ast, &h.effect_name, ""))
            .collect();
        Rows {
            defaulted,
            effects,
            rows: Vec::new(),
            sites: Vec::new(),
            global_sites: Vec::new(),
            nested,
        }
    }

    /// Whether `e` is a platform effect: the prelude's, read only when the
    /// program names one, or, unnamed, the one `print` performs.
    pub fn is_platform(&self, _ast: &Ast, e: &str) -> bool {
        self.defaulted.contains(e) || (PLATFORM.contains(&e) && !self.effects.contains_key(e))
    }

    /// Resolves a call's callee `name` (in namespace `ns`) from inside `ctx`.
    pub fn resolve(&self, ast: &Ast, ctx: Option<FnId>, name: &str, ns: &str) -> Callee {
        let (leaf, q_ns, qualified) = split_name(name, ns);
        if qualified && !q_ns.is_empty() {
            // `C::m`: C resolves in the current namespace before the global
            // one (language §11.1); `::C::m` names the global C.
            let local = (!ns.is_empty() && !name.starts_with("::") && !q_ns.contains("::"))
                .then(|| Ast::qualified_name(ns, q_ns));
            let eq = local
                .filter(|l| self.effects.contains_key(l))
                .unwrap_or_else(|| effect_qname(ast, q_ns, ""));
            if let Some(&e) = self.effects.get(&eq) {
                if ast.effects[e].members.iter().any(|m| m.name == leaf) {
                    return Callee::Op(eq, leaf.to_string());
                }
                return Callee::None;
            }
        }
        if !qualified {
            // Past a handler's copy of a top-level function, only what the
            // handler generated for it is in scope (§11.1).
            let mut generated_only = false;
            let mut c = ctx;
            while let Some(f) = c {
                if let Some(ns_fns) = self.nested.get(leaf) {
                    let here: Vec<FnId> = ns_fns
                        .iter()
                        .copied()
                        .filter(|&n| ast.functions[n].outer == Some(f))
                        .filter(|&n| !generated_only || ast.is_handler_generated(n))
                        .collect();
                    if !here.is_empty() {
                        return Callee::Fns(here);
                    }
                }
                generated_only |= ast.is_top_level_copy(f);
                c = ast.functions[f].outer;
            }
        }
        // The innermost namespace-level declaration of the name (§11.1).
        let std = ctx.is_some_and(|f| ast.std_at(ast.functions[f].line));
        let fns = ast.lookup_functions_in(name, ns, std);
        if !fns.is_empty() {
            return Callee::Fns(fns.to_vec());
        }
        if ast.lookup_kind(name, ns, std).is_some() {
            return Callee::None;
        }
        if !qualified || q_ns.is_empty() {
            if leaf == "print" {
                return Callee::Print;
            }
            if THREAD_BUILTINS.contains(&leaf) {
                return Callee::Thread(leaf.to_string());
            }
        }
        Callee::None
    }

    /// Whether `name` names a nested function declared in `ctx` or a
    /// function around it.
    pub fn nested_here(&self, ast: &Ast, ctx: Option<FnId>, name: &str) -> bool {
        matches!(self.resolve(ast, ctx, name, ""), Callee::Fns(fs)
            if !fs.is_empty() && fs.iter().all(|&f| ast.functions[f].is_nested))
    }

    /// The row of an overload set: what any of its members performs.
    pub fn row_of(&self, fns: &[FnId]) -> Row {
        let mut r = Row::new();
        for &f in fns {
            if let Some(fr) = self.rows.get(f) {
                for (k, v) in fr {
                    r.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
        }
        r
    }

    pub fn analyze(&mut self, ast: &Ast) {
        let n = ast.functions.len();
        self.rows = vec![Row::new(); n];
        self.sites = Vec::with_capacity(n);
        for f in 0..n {
            let sf = &ast.functions[f];
            let mut sites = Vec::new();
            // (An extern's written row is empty, parser/capability.rs.)
            if sf.is_extern {
                if !sf.has_effect_row {
                    self.rows[f].insert(FOREIGN.into(), FOREIGN.into());
                }
            } else if let Some(body) = sf.body {
                let mut w = SiteWalk::new(self, ast, Some(f));
                w.walk(body, &mut Vec::new());
                sites = w.sites;
            }
            self.sites.push(sites);
        }
        let globals = ast.globals.clone();
        for g in globals {
            let mut w = SiteWalk::new(self, ast, None);
            w.walk(g, &mut Vec::new());
            self.global_sites.extend(w.sites);
        }
        let written: Vec<HashMap<String, String>> = (0..n)
            .map(|f| {
                let sf = &ast.functions[f];
                sf.effects
                    .iter()
                    .map(|e| {
                        let q = effect_qname(ast, &e.name, &e.ns);
                        let shown = super::checks::format_effect_name(ast, &q, &e.args);
                        (q, shown)
                    })
                    .collect()
            })
            .collect();
        loop {
            let mut changed = false;
            for (f, wf) in written.iter().enumerate() {
                if ast.functions[f].is_extern {
                    continue;
                }
                let mut add = Row::new();
                for s in &self.sites[f] {
                    self.site_effects(s, |e, shown| {
                        if !self.rows[f].contains_key(e) && !add.contains_key(e) {
                            let shown = wf.get(e).cloned().unwrap_or(shown.to_string());
                            add.insert(e.to_string(), shown);
                        }
                    });
                }
                if !add.is_empty() {
                    changed = true;
                    self.rows[f].extend(add);
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// The sites of a body outside any function (a default handler's).
    pub fn member_sites(&self, ast: &Ast, m: &HandlerMember) -> Vec<Site> {
        let mut w = SiteWalk::new(self, ast, None);
        let mut locals: Locals = m
            .params
            .iter()
            .map(|p| (p.name.clone(), crate::diag::Line::default()))
            .collect();
        local_positions(ast, m.body, &mut locals);
        w.locals = Some(locals);
        w.walk(m.body, &mut Vec::new());
        w.sites
    }

    /// Calls `f` with each effect a site performs and does not handle.
    pub fn site_effects(&self, s: &Site, mut f: impl FnMut(&str, &str)) {
        match &s.kind {
            SiteKind::Effect(e, shown) => {
                if !s.handled.contains(e) {
                    f(e, shown);
                }
            }
            SiteKind::Calls(fns) => {
                for &c in fns {
                    if let Some(r) = self.rows.get(c) {
                        for (e, shown) in r {
                            if !s.handled.contains(e) {
                                f(e, shown);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Collects one function's sites (or a global initializer's).
pub(super) struct SiteWalk<'r, 'a> {
    pub(super) rows: &'r Rows,
    pub(super) ast: &'a Ast,
    ctx: Option<FnId>,
    pub(super) sites: Vec<Site>,
    locals: Option<Locals>,
    /// The call being walked: a local counts only if bound before it.
    at: crate::diag::Line,
    /// The parameter defaults being walked for the calls omitting them.
    pub(super) in_defaults: Vec<(FnId, usize)>,
}

impl<'r, 'a> SiteWalk<'r, 'a> {
    pub(super) fn new(rows: &'r Rows, ast: &'a Ast, ctx: Option<FnId>) -> Self {
        SiteWalk {
            rows,
            ast,
            ctx,
            sites: Vec::new(),
            locals: None,
            at: crate::diag::Line::default(),
            in_defaults: Vec::new(),
        }
    }

    pub(super) fn site(&mut self, node: NodeId, handled: &[String], kind: SiteKind, what: &str) {
        self.sites.push(Site {
            node,
            handled: handled.to_vec(),
            kind,
            what: what.to_string(),
        });
    }

    /// A call of `print` or `str` renders through the user `format`
    /// overloads, so a function with an inferred row performs theirs.
    fn render_site(&mut self, n: NodeId, name: &str, ns: &str, handled: &[String]) {
        if !ns.is_empty() || !matches!(name, "print" | "str") {
            return;
        }
        let Some(ctx) = self.ctx else { return };
        // A local, parameter, generic or nested function of that name
        // shadows os's (language §7.5).
        if self.is_local(name) || self.rows.nested_here(self.ast, self.ctx, name) {
            return;
        }
        let Some(mut fns) = self
            .ast
            .find_ns("")
            .and_then(|t| t.function_map.get("format"))
            .cloned()
        else {
            return;
        };
        // A written row admits the overloads whose written rows it covers.
        if self.ast.functions[ctx].has_effect_row {
            let ast = self.ast;
            let q = |e: &EffectRef| effect_qname(ast, &e.name, &e.ns);
            let mine: HashSet<String> = ast.functions[ctx].effects.iter().map(q).collect();
            fns.retain(|&f| {
                let sf = &ast.functions[f];
                sf.has_effect_row
                    && !sf.effects.is_empty()
                    && sf.effects.iter().all(|e| mine.contains(&q(e)))
            });
            if fns.is_empty() {
                return;
            }
        }
        self.site(n, handled, SiteKind::Calls(fns), "format");
    }

    /// The overloads of a call that its arguments do not plainly rule out:
    /// the arity and the obvious kind of each argument (a literal, or a
    /// parameter of the function around the call). All of them if none fit.
    fn narrow(&self, fns: Vec<FnId>, args: &[NodeId]) -> Vec<FnId> {
        if fns.len() < 2 {
            return fns;
        }
        let kept: Vec<FnId> = fns
            .iter()
            .copied()
            .filter(|&f| {
                let ps = &self.ast.functions[f].params;
                let required = ps.iter().filter(|p| p.default_val.is_none()).count();
                args.len() <= ps.len()
                    && args.len() >= required
                    && args.iter().zip(ps).all(|(&a, p)| {
                        match (self.arg_kind(a), p.ty.and_then(|t| self.type_kind(t))) {
                            (Some(x), Some(y)) => x == y,
                            _ => true,
                        }
                    })
            })
            .collect();
        if kept.is_empty() { fns } else { kept }
    }

    fn arg_kind(&self, a: NodeId) -> Option<Kind> {
        match &self.ast.nodes[a].kind {
            NodeKind::IntLit { .. } => Some(Kind::Int),
            NodeKind::BoolLit(_) => Some(Kind::Bool),
            NodeKind::StrLit { .. } => Some(Kind::Seq),
            NodeKind::Ident { name, ns } if ns.is_empty() => {
                let mut c = self.ctx;
                while let Some(f) = c {
                    let sf = &self.ast.functions[f];
                    if let Some(p) = sf.params.iter().find(|p| p.name == *name) {
                        return p.ty.and_then(|t| self.type_kind(t));
                    }
                    c = lexical_outer(self.ast, f);
                }
                None
            }
            _ => None,
        }
    }

    fn type_kind(&self, t: TypeId) -> Option<Kind> {
        match &self.ast.types[t].kind {
            TypeKind::PrimInt(_) => Some(Kind::Int),
            TypeKind::PrimBool => Some(Kind::Bool),
            TypeKind::Slice { .. } | TypeKind::Array { .. } => Some(Kind::Seq),
            _ => None,
        }
    }

    /// Whether `name` names a parameter, generic or local of the function
    /// rather than a function.
    fn is_local(&mut self, name: &str) -> bool {
        if self.locals.is_none() {
            self.locals = Some(local_positions_of(self.ast, self.ctx));
        }
        bound_before(
            self.ast,
            self.ctx,
            self.locals.as_ref().unwrap(),
            name,
            self.at,
        )
    }

    pub(super) fn walk(&mut self, n: NodeId, handled: &mut Vec<String>) {
        let ast = self.ast;
        match &ast.nodes[n].kind {
            NodeKind::FnDecl(_) => return,
            NodeKind::WithExpr {
                handler_name,
                handler_args,
                inline_members,
                is_inline,
                body,
                ..
            } => {
                for &a in handler_args {
                    self.walk(a, handled);
                }
                for m in inline_members {
                    self.walk(m.body, handled);
                }
                if !is_inline && let Some(h) = named_handler(ast, handler_name) {
                    for m in &ast.handlers[h].members {
                        self.walk(m.body, handled);
                    }
                }
                let es = with_effects(ast, n);
                let pushed = es.len();
                handled.extend(es);
                self.walk(*body, handled);
                handled.truncate(handled.len() - pushed);
                return;
            }
            NodeKind::Call { callee, args, .. } => {
                self.at = ast.nodes[n].line;
                let mut spawn = false;
                match &ast.nodes[*callee].kind {
                    NodeKind::Ident { name, ns } => {
                        self.render_site(n, name, ns, handled);
                        match self.rows.resolve(ast, self.ctx, name, ns) {
                            Callee::Op(e, op) => {
                                let what = format!("{e}::{op}");
                                self.site(n, handled, SiteKind::Effect(e.clone(), e), &what);
                            }
                            Callee::Print if !self.is_local("print") => {
                                let k = SiteKind::Effect("Stdio".into(), "Stdio".into());
                                self.site(n, handled, k, "print");
                            }
                            Callee::Thread(b) => {
                                spawn = b.starts_with("thread_spawn");
                                let k = SiteKind::Effect(THREAD.into(), THREAD.into());
                                self.site(n, handled, k, &b);
                            }
                            Callee::Fns(fns) => {
                                // A qualified call (`tc::depth(..)`) never
                                // names a local of its leaf's name.
                                let (leaf, _, qualified) = split_name(name, ns);
                                let fns = self.narrow(fns, args);
                                if qualified || !self.is_local(leaf) {
                                    self.default_sites(n, &fns, args.len(), handled, leaf);
                                    self.site(n, handled, SiteKind::Calls(fns), leaf);
                                }
                            }
                            Callee::Print | Callee::None => {}
                        }
                    }
                    NodeKind::Dot { name, .. } => {
                        if let Callee::Fns(fns) = self.rows.resolve(ast, self.ctx, name, "") {
                            self.default_sites(n, &fns, args.len() + 1, handled, name);
                            self.site(n, handled, SiteKind::Calls(fns), name);
                        }
                    }
                    _ => {}
                }
                for (i, &a) in args.iter().enumerate() {
                    if let NodeKind::Ident { name, ns } = &ast.nodes[a].kind
                        && !(spawn && i == 0)
                        && let Callee::Fns(fns) = self.rows.resolve(ast, self.ctx, name, ns)
                        && !self.is_local(split_name(name, ns).0)
                    {
                        self.site(a, handled, SiteKind::Calls(fns), name);
                    }
                }
            }
            _ => {}
        }
        let mut kids = Vec::new();
        children(ast, n, |c| kids.push(c));
        for c in kids {
            self.walk(c, handled);
        }
    }
}

/// The names `ctx` and the functions around it bind: parameters, generics,
/// locals, loop variables, pattern binders and block parameters.
pub fn locals_of(ast: &Ast, ctx: Option<FnId>) -> HashSet<String> {
    let mut s = HashSet::new();
    let mut c = ctx;
    while let Some(g) = c {
        let sf = &ast.functions[g];
        s.extend(sf.params.iter().map(|p| p.name.clone()));
        s.extend(sf.generics.iter().map(|p| p.name.clone()));
        if let Some(b) = sf.body {
            local_names(ast, b, &mut s);
        }
        c = lexical_outer(ast, g);
    }
    s
}

/// The names `locals_of` gives, each with where it is first bound (the
/// start, line 0, for parameters and generics): a local hides a function of
/// its name only after its declaration (language §11.1).
pub type Locals = HashMap<String, crate::diag::Line>;

pub fn local_positions_of(ast: &Ast, ctx: Option<FnId>) -> Locals {
    let mut out = Locals::new();
    let mut c = ctx;
    while let Some(g) = c {
        let sf = &ast.functions[g];
        for n in sf
            .params
            .iter()
            .map(|p| &p.name)
            .chain(sf.generics.iter().map(|p| &p.name))
        {
            out.insert(n.clone(), crate::diag::Line::default());
        }
        if let Some(b) = sf.body {
            local_positions(ast, b, &mut out);
        }
        c = lexical_outer(ast, g);
    }
    out
}

fn local_positions(ast: &Ast, n: NodeId, out: &mut Locals) {
    let mut own = Vec::new();
    match &ast.nodes[n].kind {
        NodeKind::FnDecl(_) => return,
        NodeKind::VarDecl { names, .. } => own.extend(names.iter().cloned()),
        NodeKind::FunVal { params, .. } => own.extend(params.iter().map(|p| p.name.clone())),
        NodeKind::ForLoop { var, idx_var, .. } => {
            own.push(var.clone());
            own.push(idx_var.clone());
        }
        NodeKind::MatchExpr { arms, .. } => own.extend(
            arms.iter()
                .filter_map(|a| a.pat.as_ref().map(|p| p.binder.clone())),
        ),
        NodeKind::WithExpr { inline_members, .. } => {
            for m in inline_members {
                own.extend(m.params.iter().map(|p| p.name.clone()));
            }
        }
        _ => {}
    }
    // A `let`'s names are bound after its initializer (`let depth =
    // depth(1);` calls the function), so from its last position on.
    let at = if matches!(ast.nodes[n].kind, NodeKind::VarDecl { .. }) {
        last_position(ast, n)
    } else {
        ast.nodes[n].line
    };
    for name in own {
        let e = out.entry(name).or_insert(at);
        if (at.line, at.col) < (e.line, e.col) {
            *e = at;
        }
    }
    children(ast, n, |c| local_positions(ast, c, out));
}

fn last_position(ast: &Ast, n: NodeId) -> crate::diag::Line {
    let mut last = ast.nodes[n].line;
    children(ast, n, |c| {
        let l = last_position(ast, c);
        if l.file_idx == last.file_idx && (l.line, l.col) > (last.line, last.col) {
            last = l;
        }
    });
    last
}

/// Whether `name` is bound in `locals` (those of `ctx`) before position
/// `at`, and no nested function of its name declared since hides it there
/// (language §11.1).
pub fn bound_before(
    ast: &Ast,
    ctx: Option<FnId>,
    locals: &Locals,
    name: &str,
    at: crate::diag::Line,
) -> bool {
    let Some(&l) = locals.get(name) else {
        return false;
    };
    let before = |a: crate::diag::Line, b: crate::diag::Line| {
        a.file_idx == b.file_idx && (a.line, a.col) < (b.line, b.col)
    };
    if !(l.line == 0 || l.file_idx != at.file_idx || before(l, at)) {
        return false;
    }
    let mut c = ctx;
    while let Some(g) = c {
        if ast.functions.iter().any(|f| {
            f.is_nested
                && f.outer == Some(g)
                && f.name == name
                && (l.line == 0 || before(l, f.line))
                && before(f.line, at)
        }) {
            return false;
        }
        c = lexical_outer(ast, g);
    }
    true
}

/// The function whose locals are in scope around `f`'s: none around a
/// handler's copy of a top-level function, declared where the handler is
/// installed but naming no local there (§11.1).
pub fn lexical_outer(ast: &Ast, f: FnId) -> Option<FnId> {
    if ast.is_top_level_copy(f) {
        return None;
    }
    ast.functions[f].outer
}

pub fn local_names(ast: &Ast, n: NodeId, out: &mut HashSet<String>) {
    match &ast.nodes[n].kind {
        NodeKind::VarDecl { names, .. } => out.extend(names.iter().cloned()),
        NodeKind::FunVal { params, .. } => out.extend(params.iter().map(|p| p.name.clone())),
        NodeKind::ForLoop { var, idx_var, .. } => {
            out.insert(var.clone());
            out.insert(idx_var.clone());
        }
        NodeKind::MatchExpr { arms, .. } => {
            for a in arms {
                if let Some(p) = &a.pat {
                    out.insert(p.binder.clone());
                }
            }
        }
        NodeKind::WithExpr { inline_members, .. } => {
            for m in inline_members {
                out.extend(m.params.iter().map(|p| p.name.clone()));
            }
        }
        NodeKind::FnDecl(_) => return,
        _ => {}
    }
    children(ast, n, |c| local_names(ast, c, out));
}
