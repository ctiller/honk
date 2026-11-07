//! Handler operations as functions (effects §3.2 cases 1 and 2), and the
//! `Check` handler's guards (§3.3).

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::diag::Line;
use crate::token::TType;

pub fn new_function(
    name: String,
    params: Vec<Param>,
    rets: Vec<TypeId>,
    body: Option<NodeId>,
    is_nested: bool,
    line: Line,
) -> SFunction {
    let has_rets = !rets.is_empty();
    SFunction {
        name: name.clone(),
        ns: String::new(),
        qname: name,
        cname: String::new(),
        dylib: String::new(),
        is_pub: false,
        is_nested,
        is_extern: false,
        is_export: false,
        is_rec: false,
        is_thread: false,
        is_spec: false,
        is_property: false,
        is_proof: false,
        is_demand: false,
        is_by_only: false,
        checkfree: false,
        reads_all_tops: false,
        takes_loc: false,
        verified_props: Vec::new(),
        outer: None,
        generics: Vec::new(),
        params,
        has_rets,
        rets,
        has_effect_row: false,
        effects: Vec::new(),
        contracts: Vec::new(),
        body,
        by_block: None,
        broken: false,
        broken_sig: false,
        specs: Vec::new(),
        line,
        name_at: line,
        end: line,
        doc: String::new(),
    }
}

/// Whether type `t` mentions one of the generic parameters `names`.
fn mentions(ast: &Ast, t: TypeId, names: &[GenericParam]) -> bool {
    match &ast.types[t].kind {
        TypeKind::Generic { name, args, .. } | TypeKind::Unresolved { name, args, .. } => {
            names.iter().any(|g| &g.name == name) || args.iter().any(|&a| mentions(ast, a, names))
        }
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            mentions(ast, *sub, names)
        }
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| mentions(ast, a, names))
        }
        _ => false,
    }
}

/// An effect declaration's type `t` for the effect's arguments `args`: a
/// generic parameter becomes its argument; None where that is not known.
fn subst(ast: &Ast, eff: EffectId, args: &[TypeId], t: TypeId) -> Option<TypeId> {
    let generics = &ast.effects[eff].generics;
    if let TypeKind::Generic { name, .. } | TypeKind::Unresolved { name, .. } = &ast.types[t].kind
        && let Some(i) = generics.iter().position(|g| &g.name == name)
    {
        return args.get(i).copied();
    }
    (!mentions(ast, t, generics)).then_some(t)
}

/// A function `name` for handler operation `m` of effect `eff` (with
/// arguments `args`): its parameters are the operation's, without the
/// continuation, and a body that resumes in tail position returns instead.
pub fn op_function(
    ast: &mut Ast,
    eff: Option<EffectId>,
    args: &[TypeId],
    m: &HandlerMember,
    name: String,
    top: bool,
    region: &str,
) -> FnId {
    let decl = eff.and_then(|e| {
        ast.effects[e]
            .members
            .iter()
            .find(|d| d.name == m.name)
            .cloned()
    });
    let has_k = m.params.iter().any(|p| p.is_tracked);
    let mut params: Vec<Param> = m.params.iter().filter(|p| !p.is_tracked).cloned().collect();
    let mut rets = Vec::new();
    if let (Some(e), Some(d)) = (eff, &decl) {
        for (i, p) in params.iter_mut().enumerate() {
            if p.ty.is_none() {
                p.ty = d
                    .params
                    .get(i)
                    .and_then(|dp| dp.ty)
                    .and_then(|t| subst(ast, e, args, t))
                    .filter(|&t| !mentions(ast, t, &d.generics));
            }
        }
        // A result naming the member's own generics (`-> T`, effects §3.3)
        // is the call site's to choose: honk0 leaves it to inference.
        let r: Vec<Option<TypeId>> = d
            .rets
            .iter()
            .map(|&t| subst(ast, e, args, t).filter(|&t| !mentions(ast, t, &d.generics)))
            .collect();
        if r.iter().all(|t| t.is_some()) {
            rets = r.into_iter().flatten().collect();
        }
    }
    let body = clone_tree(ast, m.body);
    if has_k {
        rewrite_resume_to_return(ast, body, m.line);
    }
    super::exits::rewrite_exits(ast, body, region);
    let mut sf = new_function(name, params, rets, Some(body), !top, m.line);
    // A body for a member declared checkfree must be (proofs §4.1).
    sf.checkfree = decl.as_ref().is_some_and(|d| d.checkfree);
    let fid = ast.functions.len();
    ast.functions.push(sf);
    fid
}

fn resume_value(ast: &mut Ast, n: NodeId, line: Line) -> Option<NodeId> {
    let NodeKind::Call { callee, args, .. } = &ast.nodes[n].kind else {
        return None;
    };
    if !matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == "resume") {
        return None;
    }
    match args.get(1) {
        Some(&v) => Some(v),
        None => Some(ast.new_node(NodeKind::NullLit, line)),
    }
}

/// `resume(k, v)` in tail position, or as a statement, returns v.
fn rewrite_resume_to_return(ast: &mut Ast, body: NodeId, line: Line) {
    let NodeKind::Block { stmts, tail, .. } = ast.nodes[body].kind.clone() else {
        return;
    };
    if let Some(t) = tail
        && let Some(v) = resume_value(ast, t, line)
    {
        if let NodeKind::Block { tail, .. } = &mut ast.nodes[body].kind {
            *tail = Some(v);
        }
        return;
    }
    let mut out = stmts.clone();
    for s in &mut out {
        if let Some(v) = resume_value(ast, *s, line) {
            let ret = NodeKind::Return {
                vals: vec![v],
                from: String::new(),
                ns: String::new(),
            };
            *s = ast.new_node(ret, line);
        }
    }
    if let NodeKind::Block { stmts, .. } = &mut ast.nodes[body].kind {
        *stmts = out;
    }
}

pub fn lower_check_handler(
    ast: &mut Ast,
    with_nid: NodeId,
    members: &[HandlerMember],
    body_nid: NodeId,
    line: Line,
) {
    let mut new_guards = Vec::new();

    if let Some(div_m) = members.iter().find(|m| m.name == "divide") {
        let mut div_calls = Vec::new();
        let mut to_visit = vec![body_nid];
        while let Some(curr) = to_visit.pop() {
            if let NodeKind::Binary {
                op: TType::Div,
                rhs,
                ..
            } = ast.nodes[curr].kind
            {
                div_calls.push(rhs);
            }
            children(ast, curr, |c| to_visit.push(c));
        }
        for rhs in div_calls {
            let zero = ast.new_node(
                NodeKind::IntLit {
                    val: 0,
                    attr: String::new(),
                    is_uns: false,
                },
                line,
            );
            let cond = ast.new_node(
                NodeKind::Binary {
                    op: TType::Eq,
                    lhs: rhs,
                    rhs: zero,
                },
                line,
            );
            let then_b = clone_tree(ast, div_m.body);
            new_guards.push(ast.new_node(
                NodeKind::IfExpr {
                    cond,
                    then_b,
                    else_b: None,
                },
                line,
            ));
        }
    }

    if let Some(idx_m) = members.iter().find(|m| m.name == "index") {
        let mut idx_calls = Vec::new();
        let mut to_visit = vec![body_nid];
        while let Some(curr) = to_visit.pop() {
            if let NodeKind::Index { obj, idx } = ast.nodes[curr].kind {
                idx_calls.push((obj, idx));
            }
            children(ast, curr, |c| to_visit.push(c));
        }
        for (obj, idx) in idx_calls {
            let zero = ast.new_node(
                NodeKind::IntLit {
                    val: 0,
                    attr: String::new(),
                    is_uns: false,
                },
                line,
            );
            let c1 = ast.new_node(
                NodeKind::Binary {
                    op: TType::Lt,
                    lhs: idx,
                    rhs: zero,
                },
                line,
            );
            let dot_len = ast.new_node(
                NodeKind::Dot {
                    obj,
                    name: "len".to_string(),
                    ns: String::new(),
                    incomplete: false,
                },
                line,
            );
            let c2 = ast.new_node(
                NodeKind::Binary {
                    op: TType::GtEq,
                    lhs: idx,
                    rhs: dot_len,
                },
                line,
            );
            let cond = ast.new_node(
                NodeKind::Binary {
                    op: TType::OrOr,
                    lhs: c1,
                    rhs: c2,
                },
                line,
            );

            let let_i = ast.new_node(
                NodeKind::VarDecl {
                    is_var: false,
                    is_const: false,
                    is_global: false,
                    is_pub: false,
                    by_ref: false,
                    results: false,
                    names: vec!["i".to_string()],
                    ns: String::new(),
                    ty: None,
                    inits: vec![idx],
                    doc: String::new(),
                },
                line,
            );
            let let_len = ast.new_node(
                NodeKind::VarDecl {
                    is_var: false,
                    is_const: false,
                    is_global: false,
                    is_pub: false,
                    by_ref: false,
                    results: false,
                    names: vec!["len".to_string()],
                    ns: String::new(),
                    ty: None,
                    inits: vec![dot_len],
                    doc: String::new(),
                },
                line,
            );

            let cloned_body = clone_tree(ast, idx_m.body);
            let mut then_stmts = vec![let_i, let_len];
            let mut then_tail = None;
            if let NodeKind::Block {
                ref stmts, tail, ..
            } = ast.nodes[cloned_body].kind
            {
                then_stmts.extend(stmts);
                then_tail = tail;
            } else {
                then_stmts.push(cloned_body);
            }
            let then_b = ast.new_node(
                NodeKind::Block {
                    stmts: then_stmts,
                    tail: then_tail,
                    broken_at: -1,
                },
                line,
            );
            new_guards.push(ast.new_node(
                NodeKind::IfExpr {
                    cond,
                    then_b,
                    else_b: None,
                },
                line,
            ));
        }
    }

    if !new_guards.is_empty()
        && let NodeKind::Block { ref mut stmts, .. } = ast.nodes[body_nid].kind
    {
        let mut combined = new_guards;
        combined.extend(stmts.iter().copied());
        *stmts = combined;
    }

    let body_kind = ast.nodes[body_nid].kind.clone();
    let body_end = ast.nodes[body_nid].end;
    ast.nodes[with_nid].kind = body_kind;
    ast.nodes[with_nid].end = body_end;
}
