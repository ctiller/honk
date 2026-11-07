//! `with Abort` and `with Check` (effects §3.3) as catch regions. A failed
//! check or an abort anywhere under the region longjmps to the frame the
//! region pushed (runtime catch.rs), so
//!
//! ```text
//! with Abort { effect abort(msg) { B } } { R }
//! ```
//!
//! becomes
//!
//! ```text
//! { fn __region_N() { R }  fn __abort_N(msg: const u8[:]) { B }
//!   let d = platform::catch_depth(); defer platform::catch_end(d);
//!   if platform::catch_abort() { __region_N() }
//!   else { var m: u8[>..] = []; platform::caught_msg(m); __abort_N(m) } }
//! ```
//!
//! `unwind e` returns `e` from the member's function, which is the region's
//! value. `Abort::abort(msg)` is the `abort` builtin.

use super::handlers::new_function;
use crate::ast::*;
use crate::diag::Line;
use crate::token::TType;

/// Check's members in the runtime's order (GS_FAIL_KIND), with their
/// parameters (all `i64` but `contract`'s message).
const CHECK: [(&str, usize); 8] = [
    ("index", 2),
    ("range", 3),
    ("capacity", 2),
    ("overflow", 0),
    ("divide", 0),
    ("convert", 1),
    ("stack", 0),
    ("contract", 1),
];

struct B<'a> {
    ast: &'a mut Ast,
    line: Line,
}

impl B<'_> {
    fn node(&mut self, k: NodeKind) -> NodeId {
        self.ast.new_node(k, self.line)
    }
    fn ident(&mut self, name: &str, ns: &str) -> NodeId {
        self.node(NodeKind::Ident {
            name: name.into(),
            ns: ns.into(),
        })
    }
    fn call(&mut self, name: &str, ns: &str, args: Vec<NodeId>) -> NodeId {
        let callee = self.ident(name, ns);
        self.node(NodeKind::Call {
            callee,
            tyargs: Vec::new(),
            args,
            trailing: None,
        })
    }
    fn int(&mut self, val: i64) -> NodeId {
        self.node(NodeKind::IntLit {
            val,
            attr: String::new(),
            is_uns: false,
        })
    }
    fn decl(&mut self, name: &str, is_var: bool, ty: Option<TypeId>, init: NodeId) -> NodeId {
        self.node(NodeKind::VarDecl {
            is_var,
            is_const: false,
            is_global: false,
            is_pub: false,
            by_ref: false,
            results: false,
            names: vec![name.into()],
            ns: String::new(),
            ty,
            inits: vec![init],
            doc: String::new(),
        })
    }
    fn block(&mut self, stmts: Vec<NodeId>, tail: Option<NodeId>) -> NodeId {
        self.node(NodeKind::Block {
            stmts,
            tail,
            broken_at: -1,
        })
    }
    fn func(
        &mut self,
        name: &str,
        params: Vec<Param>,
        body: NodeId,
        owner: Option<FnId>,
    ) -> NodeId {
        let mut sf = new_function(name.into(), params, Vec::new(), Some(body), true, self.line);
        sf.outer = owner;
        let f = self.ast.functions.len();
        self.ast.functions.push(sf);
        self.node(NodeKind::FnDecl(f))
    }
    fn i64_type(&mut self) -> TypeId {
        self.ast
            .new_type(TypeKind::PrimInt(crate::token::IntStorage::I64), self.line)
    }
    fn text_type(&mut self) -> TypeId {
        let u8t = self
            .ast
            .new_type(TypeKind::PrimInt(crate::token::IntStorage::U8), self.line);
        let t = self.ast.new_type(TypeKind::Slice { sub: u8t }, self.line);
        self.ast.types[t].cq = true;
        t
    }
    /// `var m: u8[>..] = []; platform::caught_msg(m);` and `m`.
    fn caught_msg(&mut self, n: usize, stmts: &mut Vec<NodeId>) -> NodeId {
        let name = format!("__caught_{n}");
        let lit = self.node(NodeKind::ArrayLit {
            elems: Vec::new(),
            fill_val: None,
            fill_count: None,
            cap_expr: None,
        });
        let u8t = self
            .ast
            .new_type(TypeKind::PrimInt(crate::token::IntStorage::U8), self.line);
        let ty = self.ast.new_type(
            TypeKind::Array {
                akind: crate::token::ArrayKind::Grow,
                sub: u8t,
                size_expr: None,
                len_storage: None,
                size: -1,
            },
            self.line,
        );
        let d = self.decl(&name, true, Some(ty), lit);
        let m = self.ident(&name, "");
        let c = self.call("caught_msg", "platform", vec![m]);
        stmts.push(d);
        stmts.push(c);
        self.ident(&name, "")
    }
}

/// Whether `n` is a `with Abort` or `with Check` (with inline members).
pub fn is_catch(ast: &Ast, n: NodeId) -> bool {
    matches!(&ast.nodes[n].kind, NodeKind::WithExpr { handler_name, is_inline: true, .. }
        if handler_name == "Abort" || handler_name == "Check")
}

/// Lowers every `with Abort` / `with Check` region and `Abort::abort` call.
pub fn lower_catches(ast: &mut Ast) {
    let mut owner: Vec<Option<FnId>> = vec![None; ast.nodes.len()];
    for (f, sf) in ast.functions.iter().enumerate() {
        if let Some(b) = sf.body {
            mark_owner(ast, b, f, &mut owner);
        }
    }
    let mut next = 0;
    for (n, &own) in owner.iter().enumerate() {
        if let NodeKind::Call { callee, .. } = ast.nodes[n].kind
            && let NodeKind::Ident { name, ns } = &ast.nodes[callee].kind
            && split_name(name, ns).0 == "abort"
            && split_name(name, ns).1 == "Abort"
        {
            ast.nodes[callee].kind = NodeKind::Ident {
                name: "abort".into(),
                ns: String::new(),
            };
        }
        if is_catch(ast, n) {
            next += 1;
            lower_one(ast, n, own, next);
        }
    }
}

fn mark_owner(ast: &Ast, n: NodeId, f: FnId, owner: &mut [Option<FnId>]) {
    if n < owner.len() {
        owner[n] = Some(f);
    }
    if matches!(ast.nodes[n].kind, NodeKind::FnDecl(_)) {
        return;
    }
    let mut kids = Vec::new();
    crate::clone::children(ast, n, |c| kids.push(c));
    for c in kids {
        mark_owner(ast, c, f, owner);
    }
}

fn lower_one(ast: &mut Ast, n: NodeId, owner: Option<FnId>, k: usize) {
    let NodeKind::WithExpr {
        handler_name,
        inline_members,
        body,
        ..
    } = ast.nodes[n].kind.clone()
    else {
        return;
    };
    let line = ast.nodes[n].line;
    let check = handler_name == "Check";
    let mut b = B { ast, line };
    let mut stmts = Vec::new();
    let region = format!("__region_c{k}");
    stmts.push(b.func(&region, Vec::new(), body, owner));
    let mut members: Vec<(String, usize)> = Vec::new();
    for m in &inline_members {
        let name = format!("__catch{k}_{}", m.name);
        let mut params = m.params.clone();
        let arity = CHECK.iter().find(|c| c.0 == m.name).map_or(1, |c| c.1);
        for (i, p) in params.iter_mut().enumerate() {
            if p.ty.is_none() {
                let text = !check || (m.name == "contract" && i == 0);
                p.ty = Some(if text { b.text_type() } else { b.i64_type() });
            }
        }
        let mb = crate::clone::clone_tree(b.ast, m.body);
        super::exits::rewrite_exits(b.ast, mb, "");
        stmts.push(b.func(&name, params, mb, owner));
        members.push((m.name.clone(), arity));
    }
    let depth = format!("__catch_depth_{k}");
    let dcall = b.call("catch_depth", "platform", Vec::new());
    stmts.push(b.decl(&depth, false, None, dcall));
    let dref = b.ident(&depth, "");
    let end = b.call("catch_end", "platform", vec![dref]);
    let end = b.block(vec![end], None);
    stmts.push(b.node(NodeKind::Defer(end)));
    let cond = b.call(
        if check { "catch_check" } else { "catch_abort" },
        "platform",
        Vec::new(),
    );
    let rcall = b.call(&region, "", Vec::new());
    let then_b = b.block(Vec::new(), Some(rcall));
    let else_b = if check {
        check_dispatch(&mut b, k, &members)
    } else {
        let mut es = Vec::new();
        let m = b.caught_msg(k, &mut es);
        let h = members
            .iter()
            .find(|m| m.0 == "abort")
            .map(|m| format!("__catch{k}_{}", m.0));
        let tail = match h {
            Some(h) => b.call(&h, "", vec![m]),
            None => b.call("abort", "", vec![m]),
        };
        b.block(es, Some(tail))
    };
    let iff = b.node(NodeKind::IfExpr {
        cond,
        then_b,
        else_b: Some(else_b),
    });
    b.ast.nodes[n].kind = NodeKind::Block {
        stmts,
        tail: Some(iff),
        broken_at: -1,
    };
}

/// `if kind == 1 { __catchK_index(arg0, arg1) } else if ...`: each member
/// the handler declares, by the runtime's kind number.
fn check_dispatch(b: &mut B, k: usize, members: &[(String, usize)]) -> NodeId {
    let mut stmts = Vec::new();
    let m = b.caught_msg(k, &mut stmts);
    let mut chain = b.call("abort", "", vec![m]);
    for (i, (cname, arity)) in CHECK.iter().enumerate().rev() {
        if !members.iter().any(|m| m.0 == *cname) {
            continue;
        }
        let args: Vec<NodeId> = if *cname == "contract" {
            vec![b.ident(&format!("__caught_{k}"), "")]
        } else {
            (0..*arity)
                .map(|a| {
                    let ai = b.int(a as i64);
                    b.call("caught_arg", "platform", vec![ai])
                })
                .collect()
        };
        let call = b.call(&format!("__catch{k}_{cname}"), "", args);
        let kc = b.call("caught_kind", "platform", Vec::new());
        let kv = b.int(i as i64 + 1);
        let cond = b.node(NodeKind::Binary {
            op: TType::Eq,
            lhs: kc,
            rhs: kv,
        });
        let then_b = b.block(Vec::new(), Some(call));
        let else_b = b.block(Vec::new(), Some(chain));
        chain = b.node(NodeKind::IfExpr {
            cond,
            then_b,
            else_b: Some(else_b),
        });
    }
    b.block(stmts, Some(chain))
}
