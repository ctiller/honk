//! Programs other than `main` (language §11.3), as honk0 runs them: on the
//! caller's stacks, as a call. Each program `p` gets a handle struct
//! `__program_p` holding its arguments, `__program_p_build`, and `run` and
//! `abandon` overloads, written as Honk source the loader parses after the
//! program's own files; `p.build(...)` and `Program<p>` are rewritten to
//! them before effects are lowered.

use super::{Ast, NodeKind, TypeKind};

/// The synthetic file's name.
pub const SOURCE: &str = "<programs>";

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

/// `p.build(args)` to `__program_p_build(args)`, and `Program<p>` to
/// `__program_p`.
pub fn lower_programs(ast: &mut Ast) {
    let names: std::collections::HashSet<String> = ast
        .surface
        .programs
        .keys()
        .map(|&f| ast.functions[f].qname.clone())
        .collect();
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
    for t in 0..ast.types.len() {
        let TypeKind::Unresolved { name, args, .. } = &ast.types[t].kind else {
            continue;
        };
        if name != "Program" || args.len() != 1 {
            continue;
        }
        let TypeKind::Unresolved { name: p, ns, .. } = &ast.types[args[0]].kind else {
            continue;
        };
        let q = Ast::qualified_name(ns, p);
        if !names.contains(&q) {
            continue;
        }
        let h = handle(&q);
        if let TypeKind::Unresolved { name, args, .. } = &mut ast.types[t].kind {
            *name = h;
            args.clear();
        }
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
}
