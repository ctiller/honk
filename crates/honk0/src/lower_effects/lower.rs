//! Static handler binding (effects §3.2, §3.4): each `with` becomes a block
//! declaring its operations as nested functions, an operation inside it a
//! call to one, and a call to a function performing a handled effect a call
//! to that function's copy for the handlers around the call, declared in the
//! innermost one's block.

use std::collections::{HashMap, HashSet};

use super::handlers::{lower_check_handler, op_function};
use super::rows::*;
use crate::ast::*;
use crate::clone::{ExpansionClone, children, clone_node};

/// The handlers around a point: each effect, and the `with` handling it.
type Env = Vec<(String, usize)>;

struct With {
    ops: HashMap<String, String>,
    decls: Vec<NodeId>,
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
    locals: HashMap<Option<FnId>, HashSet<String>>,
    /// The nested functions declared around here, with the handlers their
    /// declarations bound.
    declared: Vec<(String, Env)>,
}

fn mangle(s: &str) -> String {
    s.replace("::", "_")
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
        }
    }

    pub fn run(&mut self) {
        let n = self.ast.functions.len();
        for f in 0..n {
            let sf = &self.ast.functions[f];
            if sf.is_nested || sf.is_extern {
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
            None => self.rows.row_of(&fns),
        };
        // A nested function's declaration already bound the handlers around
        // it; only those installed since need a copy.
        let bound: Env = match made {
            None if fns.iter().all(|&f| self.ast.functions[f].is_nested) => {
                let leaf = split_name(name, ns).0;
                let d = self.declared.iter().rev().find(|(n, _)| n == leaf);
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
            None => format!("{ns}::{name}#{fns:?}"),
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
        for &f in &fns {
            let line = self.ast.functions[f].line;
            let decl = self.ast.new_node(NodeKind::FnDecl(f), line);
            let mut ctx = ExpansionClone::new(String::new());
            let copied = clone_node(self.ast, decl, &mut Some(&mut ctx));
            let NodeKind::FnDecl(c) = self.ast.nodes[copied].kind else {
                continue;
            };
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
            if let Some(b) = sf.body {
                retarget_returns(self.ast, b, &orig, &copy);
            }
            self.withs[at].decls.push(copied);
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
        for (i, &c) in made_fns.iter().enumerate() {
            self.ctx = if fns[i] < self.rows.rows.len() {
                Some(fns[i])
            } else {
                saved.0
            };
            self.owner = Some(c);
            if let Some(b) = self.ast.functions[c].body {
                self.walk(b, &sub);
            }
            self.declared.truncate(depth);
        }
        (self.ctx, self.owner) = saved;
        Some(copy)
    }

    /// Whether `name` is a local, parameter or generic here, not a function.
    fn is_local(&mut self, name: &str) -> bool {
        let ctx = self.ctx;
        let ast = &*self.ast;
        self.locals
            .entry(ctx)
            .or_insert_with(|| locals_of(ast, ctx))
            .contains(split_name(name, "").0)
    }

    fn walk(&mut self, n: NodeId, env: &Env) {
        match &self.ast.nodes[n].kind {
            NodeKind::WithExpr { .. } => return self.lower_with(n, env),
            NodeKind::FnDecl(f) => {
                let f = *f;
                let name = self.ast.functions[f].name.clone();
                if !self.made.contains_key(&name) {
                    self.declared.push((name, env.clone()));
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
            _ => {}
        }
        let mut kids = Vec::new();
        children(self.ast, n, |c| kids.push(c));
        for c in kids {
            self.walk(c, env);
        }
    }

    fn lower_call(&mut self, n: NodeId, env: &Env) {
        let NodeKind::Call { callee, args, .. } = self.ast.nodes[n].kind.clone() else {
            return;
        };
        let mut spawn = false;
        match self.ast.nodes[callee].kind.clone() {
            NodeKind::Ident { name, ns } => match self.callee(&name, &ns).0 {
                Callee::Thread(b) => spawn = b.starts_with("thread_spawn"),
                Callee::Op(e, op) => {
                    if let Some(&(_, w)) = env.iter().find(|(h, _)| *h == e)
                        && let Some(target) = self.withs[w].ops.get(&op)
                    {
                        let target = target.clone();
                        self.ast.nodes[callee].kind = NodeKind::Ident {
                            name: target,
                            ns: String::new(),
                        };
                    }
                }
                Callee::Print => {
                    if let Some(&(_, w)) = env.iter().find(|(h, _)| h == "Stdio")
                        && let Some(target) = self.withs[w].ops.get("write_out")
                    {
                        let target = target.clone();
                        super::defaults::print_to(self.ast, n, &target);
                    }
                }
                Callee::Fns(_) => {
                    if !env.is_empty()
                        && !self.is_local(&name)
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
                if let Some(c) = self.copy_for(&name, "", env) {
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
                && !self.is_local(&name)
                && let Some(c) = self.copy_for(&name, &ns, env)
            {
                self.ast.nodes[a].kind = NodeKind::Ident {
                    name: c,
                    ns: String::new(),
                };
            }
        }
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
            lower_check_handler(self.ast, n, &inline_members, body, line);
            return self.walk(n, env);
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
                    stmts.push(self.ast.new_node(decl, line));
                }
                (hd.members, hd.effect_args)
            }
            None => (inline_members, inline_tyargs),
        };
        let idx = self.withs.len();
        self.withs.push(With {
            ops: HashMap::new(),
            decls: Vec::new(),
            owner: self.owner,
        });
        let eff = self.rows.effects.get(&effect).copied();
        for m in &members {
            self.next += 1;
            let name = format!("__honk_op_{}_{}_{}", mangle(&effect), m.name, self.next);
            let f = op_function(self.ast, eff, &tyargs, m, name.clone(), false);
            self.ast.functions[f].outer = self.owner;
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
        let mut inner: Env = env.iter().filter(|(e, _)| *e != effect).cloned().collect();
        inner.push((effect, idx));
        self.walk(body, &inner);
        stmts.append(&mut self.withs[idx].decls);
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
fn retarget_returns(ast: &mut Ast, n: NodeId, orig: &str, copy: &str) {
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
