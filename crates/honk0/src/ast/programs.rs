//! Programs other than `main` (language §11.3), as honk0 runs them: on the
//! caller's stacks, as a call. Each program `p` gets a handle struct
//! `__program_p` holding its arguments, `__program_p_build`, and `run` and
//! `abandon` overloads, written as Honk source the loader parses after the
//! program's own files; `Program<p>` is rewritten to the handle before type
//! names resolve, and `p.build(...)` before effects are lowered.

use super::{Ast, NodeKind, TypeKind};
use crate::token::TType;

/// The synthetic file's name.
pub const SOURCE: &str = "__programs__";

fn handle(name: &str) -> String {
    format!("__program_{}", name.replace("::", "_"))
}

/// The Honk source declaring every program's handle, or None if there are
/// no programs other than `main`.
pub fn handle_source(ast: &Ast) -> Option<String> {
    let mut progs: Vec<_> = ast.surface.programs.keys().copied().collect();
    progs.sort();
    let mut s = String::new();
    for f in progs {
        let sf = &ast.functions[f];
        if sf.name == "main" && sf.ns.is_empty() {
            continue;
        }
        let h = handle(&sf.qname);
        let mut fields = Vec::new();
        let mut params = Vec::new();
        let mut args = Vec::new();
        let mut inits = Vec::new();
        for p in &sf.params {
            let mut t = String::new();
            if let Some(ty) = p.ty {
                crate::dump::dump_type(ast, ty, &mut t, usize::MAX);
            }
            fields.push(format!("{}: {t}", p.name));
            params.push(format!("{}: {t}", p.name));
            args.push(format!("h.{}", p.name));
            inits.push(format!("{0}: {0}", p.name));
        }
        let mut ret = String::new();
        if sf.has_rets {
            let mut t = String::new();
            crate::dump::dump_type_list(ast, &mut t, &sf.rets, usize::MAX);
            ret = format!(" -> {t}");
        }
        s.push_str(&format!(
            "tracked struct {h} {{ {} }}\nfn {h}_build({}) -> {h} {{ {h} {{ {} }} }}\nfn run(h: {h}){ret} {{ {}({}) }}\nfn abandon(h: {h}) {{ }}\n",
            fields.join(", "),
            params.join(", "),
            inits.join(", "),
            sf.qname,
            args.join(", ")
        ));
    }
    (!s.is_empty()).then_some(s)
}

/// `Program<p>` to `__program_p` (language §11.3: the built-in handle type),
/// before type names resolve, unless a type named `Program` is in scope
/// (§11.1 name resolution step 4).
pub fn lower_program_types(ast: &mut Ast) {
    let names = program_names(ast);
    if names.is_empty() {
        return;
    }
    for t in 0..ast.types.len() {
        let TypeKind::Unresolved { name, ns, args, .. } = &ast.types[t].kind else {
            continue;
        };
        if name != "Program" || args.len() != 1 {
            continue;
        }
        let std = ast.std_at(ast.types[t].line);
        if crate::resolve::lookup_struct_qualified(ast, name, ns, false, std).is_some()
            || crate::resolve::lookup_enum_qualified(ast, name, ns, false, std).is_some()
            || crate::resolve::lookup_alias_qualified(ast, name, ns, false, std).is_some()
        {
            continue;
        }
        let TypeKind::Unresolved { name: p, ns, .. } = &ast.types[args[0]].kind else {
            continue;
        };
        let q = Ast::qualified_name(ns, p);
        let Some(q) = [q, p.clone()].into_iter().find(|q| names.contains(q)) else {
            continue;
        };
        let h = handle(&q);
        if let TypeKind::Unresolved { name, ns, args, .. } = &mut ast.types[t].kind {
            *name = h;
            ns.clear();
            args.clear();
        }
    }
}

fn program_names(ast: &Ast) -> std::collections::HashSet<String> {
    ast.surface
        .programs
        .keys()
        .map(|&f| ast.functions[f].qname.clone())
        .collect()
}

/// `p.build(args)` to `__program_p_build(args)`.
pub fn lower_programs(ast: &mut Ast) {
    let names = program_names(ast);
    if names.is_empty() {
        return;
    }
    for n in 0..ast.nodes.len() {
        let NodeKind::Call { callee, .. } = ast.nodes[n].kind else {
            continue;
        };
        let NodeKind::Dot { obj, name, .. } = &ast.nodes[callee].kind else {
            continue;
        };
        if name != "build" {
            continue;
        }
        let NodeKind::Ident { name, ns } = &ast.nodes[*obj].kind else {
            continue;
        };
        let q = Ast::qualified_name(ns, name);
        if !names.contains(&q) {
            continue;
        }
        ast.nodes[callee].kind = NodeKind::Ident {
            name: format!("{}_build", handle(&q)),
            ns: String::new(),
        };
    }
}

/// `let u: () = f();`: a call made for its effect, then the unit value
/// (language §3.1), since honk0 compiles a `()` result as none.
pub fn lower_unit_inits(ast: &mut Ast) {
    let is_unit = |ast: &Ast, t: super::TypeId| match &ast.types[t].kind {
        TypeKind::Unresolved { name, ns, .. } => name == "Unit" && ns == "platform",
        TypeKind::Struct { st, .. } => ast.structs[*st].qname == "platform::Unit",
        _ => false,
    };
    for b in 0..ast.nodes.len() {
        let NodeKind::Block { stmts, .. } = &ast.nodes[b].kind else {
            continue;
        };
        let mut out = Vec::new();
        let mut changed = false;
        for &s in stmts.clone().iter() {
            if let NodeKind::VarDecl {
                ty: Some(t), inits, ..
            } = &ast.nodes[s].kind
                && inits.len() == 1
                && is_unit(ast, *t)
                && matches!(ast.nodes[inits[0]].kind, NodeKind::Call { .. })
            {
                let (t, call, line) = (*t, inits[0], ast.nodes[s].line);
                let unit = ast.new_node(
                    NodeKind::StructLit {
                        ty: t,
                        inits: Vec::new(),
                        default_all: false,
                    },
                    line,
                );
                if let NodeKind::VarDecl { inits, .. } = &mut ast.nodes[s].kind {
                    inits[0] = unit;
                }
                out.push(call);
                changed = true;
            }
            out.push(s);
        }
        if changed && let NodeKind::Block { stmts, .. } = &mut ast.nodes[b].kind {
            *stmts = out;
        }
    }
    for f in 0..ast.functions.len() {
        if ast.functions[f].is_nested {
            continue;
        }
        let mut scope = Vec::new();
        unit_assigns_in_fn(ast, f, &mut scope, &is_unit);
    }
}

/// The unit type of each name in scope that is declared `()`, innermost last.
type UnitScope = Vec<(String, Option<super::TypeId>)>;

fn unit_assigns_in_fn(
    ast: &mut Ast,
    f: super::FnId,
    scope: &mut UnitScope,
    is_unit: &dyn Fn(&Ast, super::TypeId) -> bool,
) {
    let mark = scope.len();
    for p in ast.functions[f].params.clone() {
        let t = p.ty.filter(|&t| is_unit(ast, t));
        scope.push((p.name, t));
    }
    if let Some(body) = ast.functions[f].body {
        unit_assigns(ast, body, scope, is_unit);
    }
    scope.truncate(mark);
}

/// `x = f();` where `x` is declared `()`: the call, then `x = ()` (language
/// §3.1), as `lower_unit_inits` does for an initializer.
fn unit_assigns(
    ast: &mut Ast,
    n: super::NodeId,
    scope: &mut UnitScope,
    is_unit: &dyn Fn(&Ast, super::TypeId) -> bool,
) {
    match ast.nodes[n].kind.clone() {
        NodeKind::Block { stmts, tail, .. } => {
            let mark = scope.len();
            let mut out = Vec::new();
            for s in stmts {
                match ast.nodes[s].kind.clone() {
                    NodeKind::VarDecl {
                        names, ty, inits, ..
                    } => {
                        for i in inits {
                            unit_assigns(ast, i, scope, is_unit);
                        }
                        let t = ty.filter(|&t| is_unit(ast, t));
                        scope.extend(names.into_iter().map(|nm| (nm, t)));
                    }
                    NodeKind::Assign {
                        op: TType::Assign,
                        lhs,
                        rhs,
                    } if matches!(ast.nodes[rhs].kind, NodeKind::Call { .. }) => {
                        let unit_t = match &ast.nodes[lhs].kind {
                            NodeKind::Ident { name, ns } if ns.is_empty() => scope
                                .iter()
                                .rev()
                                .find(|(nm, _)| nm == name)
                                .and_then(|(_, t)| *t),
                            _ => None,
                        };
                        unit_assigns(ast, rhs, scope, is_unit);
                        if let Some(t) = unit_t {
                            let line = ast.nodes[s].line;
                            let unit = ast.new_node(
                                NodeKind::StructLit {
                                    ty: t,
                                    inits: Vec::new(),
                                    default_all: false,
                                },
                                line,
                            );
                            if let NodeKind::Assign { rhs, .. } = &mut ast.nodes[s].kind {
                                *rhs = unit;
                            }
                            out.push(rhs);
                        }
                    }
                    NodeKind::FnDecl(g) => unit_assigns_in_fn(ast, g, scope, is_unit),
                    _ => unit_assigns(ast, s, scope, is_unit),
                }
                out.push(s);
            }
            if let Some(t) = tail {
                unit_assigns(ast, t, scope, is_unit);
            }
            if let NodeKind::Block { stmts, .. } = &mut ast.nodes[n].kind {
                *stmts = out;
            }
            scope.truncate(mark);
        }
        NodeKind::FnDecl(g) => unit_assigns_in_fn(ast, g, scope, is_unit),
        _ => {
            let mut kids = Vec::new();
            crate::clone::children(ast, n, |c| kids.push(c));
            for c in kids {
                unit_assigns(ast, c, scope, is_unit);
            }
        }
    }
}
