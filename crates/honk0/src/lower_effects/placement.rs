//! Where a `with` declares the copies it made (effects §3.2): beside the
//! function each copies, so the copy sees what that function's body names.

use std::collections::HashMap;

use crate::ast::*;
use crate::clone::{children, clone_fn};

/// Where functions are declared within a with's region, found in one walk
/// (each copy placed is indexed as it lands, so later copies see it).
#[derive(Default)]
struct Decls {
    /// By name, every declaration of a copy (`f__withN`), nested functions'
    /// bodies included: its block and FnDecl node.
    made: HashMap<String, Vec<(NodeId, NodeId)>>,
    /// By function, its declaration, including inside copied function bodies.
    by_function: HashMap<FnId, (NodeId, NodeId)>,
}

impl Decls {
    /// Indexes the declarations in `n`; `nested` once inside a function.
    fn add(&mut self, ast: &Ast, n: NodeId, nested: bool) {
        if let NodeKind::FnDecl(g) = ast.nodes[n].kind {
            if let Some(b) = ast.functions[g].body {
                self.add(ast, b, true);
            }
            return;
        }
        if matches!(ast.nodes[n].kind, NodeKind::FunVal { .. }) && !nested {
            // (A block literal's functions are not the region's.)
            children(ast, n, |c| self.add(ast, c, true));
            return;
        }
        if let NodeKind::Block { stmts, .. } = &ast.nodes[n].kind {
            for &s in stmts {
                if let NodeKind::FnDecl(g) = ast.nodes[s].kind {
                    let name = &ast.functions[g].name;
                    if name.contains("__with") {
                        self.made.entry(name.clone()).or_default().push((n, s));
                    }
                    self.by_function.entry(g).or_insert((n, s));
                }
            }
        }
        children(ast, n, |c| self.add(ast, c, nested));
    }
}

/// Inserts `d` right after statement `after` of block `b`.
fn insert_after(ast: &mut Ast, b: NodeId, after: NodeId, d: NodeId) {
    if let NodeKind::Block { stmts, .. } = &mut ast.nodes[b].kind
        && let Some(i) = stmts.iter().position(|&s| s == after)
    {
        stmts.insert(i + 1, d);
    }
}

/// Places each copy `d` of function `f` the with made, or appends it to
/// the with's statements.
pub fn place_copies(
    ast: &mut Ast,
    body: NodeId,
    stmts: &mut Vec<NodeId>,
    beside: Vec<(FnId, NodeId)>,
) {
    if beside.is_empty() {
        return;
    }
    let mut decls = Decls::default();
    // (The with's own statements only hold copies: a nested function is
    // found in its body.)
    for &s in stmts.iter() {
        decls.add(ast, s, true);
    }
    decls.add(ast, body, false);
    for (f, d) in beside {
        // A copy of a copy this pass made goes beside each declaration
        // of the copy inside this with, nested functions included (a
        // clone of a function holding a with keeps the copies made for
        // it): there it sees what the copy's body names, and the
        // handlers of this with around it. Declared outside this with,
        // what the copy names is visible here too.
        let name = &ast.functions[f].name;
        if name.contains("__with")
            && let Some(at) = decls.made.get(name).cloned()
        {
            for (k, (b, s)) in at.into_iter().enumerate() {
                let dk = match (k, ast.nodes[d].kind.clone()) {
                    (0, _) => d,
                    (_, NodeKind::FnDecl(g)) => {
                        let l = ast.functions[g].line;
                        clone_fn(ast, g, l).0
                    }
                    _ => d,
                };
                insert_after(ast, b, s, dk);
                decls.add_placed(ast, b, dk, true);
            }
            continue;
        }
        if let Some(&(b, s)) = decls.by_function.get(&f) {
            if let NodeKind::FnDecl(copy) = ast.nodes[d].kind {
                ast.functions[copy].outer = ast.functions[f].outer;
            }
            insert_after(ast, b, s, d);
            decls.add_placed(ast, b, d, false);
        } else {
            stmts.push(d);
        }
    }
}

impl Decls {
    /// Indexes copy `d`, just declared in block `b`.
    fn add_placed(&mut self, ast: &Ast, b: NodeId, d: NodeId, nested: bool) {
        if let NodeKind::FnDecl(g) = ast.nodes[d].kind {
            let name = &ast.functions[g].name;
            if name.contains("__with") {
                self.made.entry(name.clone()).or_default().push((b, d));
            }
            self.by_function.entry(g).or_insert((b, d));
        }
        self.add(ast, d, nested);
    }
}
