use std::collections::HashMap;

use crate::ast::*;
use crate::clone::{children, clone_tree};
use crate::diag::Line;
use crate::token::TType;

mod checks;
pub use checks::*;

fn new_function(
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
        is_simd: false,
        is_inline: false,
        is_rec: false,
        is_thread: false,
        is_spec: false,
        is_property: false,
        is_proof: false,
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
        broken: false,
        broken_sig: false,
        specs: Vec::new(),
        line,
        end: line,
        doc: String::new(),
    }
}

fn rewrite_effect_calls(
    ast: &mut Ast,
    root: NodeId,
    effect_name: &str,
    op_map: &HashMap<String, String>,
) {
    let mut to_visit = vec![root];
    while let Some(curr) = to_visit.pop() {
        if let NodeKind::Call { callee, .. } = ast.nodes[curr].kind
            && let NodeKind::Ident { ref name, ref ns } = ast.nodes[callee].kind
        {
            let (leaf, q_ns, _) = crate::ast::split_name(name, ns);
            if q_ns == effect_name
                && let Some(target) = op_map.get(leaf)
            {
                ast.nodes[callee].kind = NodeKind::Ident {
                    name: target.clone(),
                    ns: String::new(),
                };
            }
        }
        children(ast, curr, |c| to_visit.push(c));
    }
}

fn rewrite_fn_calls(ast: &mut Ast, root: NodeId, fn_map: &HashMap<String, String>) {
    let mut to_visit = vec![root];
    while let Some(curr) = to_visit.pop() {
        if let NodeKind::Call { callee, .. } = ast.nodes[curr].kind
            && let NodeKind::Ident { ref name, ref ns } = ast.nodes[callee].kind
            && ns.is_empty()
            && let Some(target) = fn_map.get(name)
        {
            ast.nodes[callee].kind = NodeKind::Ident {
                name: target.clone(),
                ns: String::new(),
            };
        }
        children(ast, curr, |c| to_visit.push(c));
    }
}

fn rewrite_resume_to_return(ast: &mut Ast, body_nid: NodeId, line: Line) {
    let (mut stmts, mut tail) = match &ast.nodes[body_nid].kind {
        NodeKind::Block { stmts, tail, .. } => (stmts.clone(), *tail),
        _ => return,
    };
    if let Some(t) = tail {
        let is_resume = if let NodeKind::Call { callee, .. } = &ast.nodes[t].kind {
            if let NodeKind::Ident { name, .. } = &ast.nodes[*callee].kind {
                name == "resume"
            } else {
                false
            }
        } else {
            false
        };
        if is_resume {
            let args = match &ast.nodes[t].kind {
                NodeKind::Call { args, .. } => args.clone(),
                _ => Vec::new(),
            };
            let arg = if args.len() >= 2 {
                args[1]
            } else {
                ast.new_node(NodeKind::NullLit, line)
            };
            tail = Some(arg);
            if let NodeKind::Block {
                tail: ref mut b_tail,
                ..
            } = ast.nodes[body_nid].kind
            {
                *b_tail = tail;
            }
            return;
        }
    }
    for s in &mut stmts {
        let is_resume = if let NodeKind::Call { callee, .. } = &ast.nodes[*s].kind {
            if let NodeKind::Ident { name, .. } = &ast.nodes[*callee].kind {
                name == "resume"
            } else {
                false
            }
        } else {
            false
        };
        if is_resume {
            let args = match &ast.nodes[*s].kind {
                NodeKind::Call { args, .. } => args.clone(),
                _ => Vec::new(),
            };
            let arg = if args.len() >= 2 {
                args[1]
            } else {
                ast.new_node(NodeKind::NullLit, line)
            };
            *s = ast.new_node(
                NodeKind::Return {
                    vals: vec![arg],
                    from: String::new(),
                    ns: String::new(),
                },
                line,
            );
        }
    }
    if let NodeKind::Block {
        stmts: ref mut b_stmts,
        ..
    } = ast.nodes[body_nid].kind
    {
        *b_stmts = stmts;
    }
}

fn lookup_effect_rets(ast: &Ast, eff_name: &str, op_name: &str, tyargs: &[TypeId]) -> Vec<TypeId> {
    if let Some(eff_id) = ast.effects.iter().position(|e| e.name == eff_name)
        && let Some(m) = ast.effects[eff_id]
            .members
            .iter()
            .find(|m| m.name == op_name)
        && !m.rets.is_empty()
    {
        return m.rets.clone();
    }
    if !tyargs.is_empty() {
        return tyargs.to_vec();
    }
    Vec::new()
}

fn specialize_effectful_callees(
    ast: &mut Ast,
    body_nid: NodeId,
    effect_name: &str,
    op_map: &HashMap<String, String>,
    block_stmts: &mut Vec<NodeId>,
    line: Line,
) {
    let effectful_fns: Vec<usize> = (0..ast.functions.len())
        .filter(|&i| {
            ast.functions[i]
                .effects
                .iter()
                .any(|e| e.name == effect_name)
        })
        .collect();
    let mut fn_map = HashMap::new();
    for ef_id in effectful_fns {
        ast.functions[ef_id].broken = true;
        let orig_sf = ast.functions[ef_id].clone();
        let spec_name = format!("__honk_spec_{}", orig_sf.name);
        fn_map.insert(orig_sf.name.clone(), spec_name.clone());
        if let Some(orig_body) = orig_sf.body {
            let spec_body = clone_tree(ast, orig_body);
            rewrite_effect_calls(ast, spec_body, effect_name, op_map);
            let sf = new_function(
                spec_name.clone(),
                orig_sf.params.clone(),
                orig_sf.rets.clone(),
                Some(spec_body),
                true,
                line,
            );
            let fid = ast.functions.len();
            ast.functions.push(sf);
            ast.ns_mut("")
                .function_map
                .entry(spec_name)
                .or_default()
                .push(fid);
            block_stmts.push(ast.new_node(NodeKind::FnDecl(fid), line));
        }
    }
    rewrite_fn_calls(ast, body_nid, &fn_map);
}

fn lower_check_handler(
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

fn lower_named_handler(
    ast: &mut Ast,
    with_nid: NodeId,
    hid: usize,
    args: &[NodeId],
    body_nid: NodeId,
    line: Line,
) {
    let h = ast.handlers[hid].clone();
    let mut block_stmts = Vec::new();

    for (param, &arg) in h.params.iter().zip(args.iter()) {
        block_stmts.push(ast.new_node(
            NodeKind::VarDecl {
                is_var: param.is_var,
                is_const: false,
                is_global: false,
                is_pub: false,
                by_ref: false,
                results: false,
                names: vec![param.name.clone()],
                ns: String::new(),
                ty: param.ty,
                inits: vec![arg],
                doc: String::new(),
            },
            line,
        ));
    }

    let mut op_map = HashMap::new();
    for m in &h.members {
        let fn_name = format!("__honk_eff_{}_{}", h.effect_name, m.name);
        op_map.insert(m.name.clone(), fn_name.clone());
        let rets = if m.name == "get" {
            h.effect_args.clone()
        } else {
            Vec::new()
        };
        let m_body = clone_tree(ast, m.body);
        let sf = new_function(
            fn_name.clone(),
            m.params.clone(),
            rets,
            Some(m_body),
            true,
            line,
        );
        let fid = ast.functions.len();
        ast.functions.push(sf);
        ast.ns_mut("")
            .function_map
            .entry(fn_name)
            .or_default()
            .push(fid);
        block_stmts.push(ast.new_node(NodeKind::FnDecl(fid), line));
    }

    rewrite_effect_calls(ast, body_nid, &h.effect_name, &op_map);
    specialize_effectful_callees(
        ast,
        body_nid,
        &h.effect_name,
        &op_map,
        &mut block_stmts,
        line,
    );

    let mut tail = None;
    if let NodeKind::Block {
        ref stmts,
        tail: btail,
        ..
    } = ast.nodes[body_nid].kind
    {
        block_stmts.extend(stmts);
        tail = btail;
    } else {
        block_stmts.push(body_nid);
    }
    ast.nodes[with_nid].kind = NodeKind::Block {
        stmts: block_stmts,
        tail,
        broken_at: -1,
    };
}

fn lower_inline_handler(
    ast: &mut Ast,
    with_nid: NodeId,
    effect_name: &str,
    inline_tyargs: &[TypeId],
    members: &[HandlerMember],
    body_nid: NodeId,
    line: Line,
) {
    let mut block_stmts = Vec::new();
    let mut op_map = HashMap::new();
    let is_top = effect_name == "Fail" || effect_name == "Yield";

    for m in members {
        let fn_name = format!("__honk_eff_{}_{}", effect_name, m.name);
        op_map.insert(m.name.clone(), fn_name.clone());

        let mut m_params = m.params.clone();
        let has_k = m_params.iter().any(|p| p.is_tracked || p.name == "k");
        m_params.retain(|p| !p.is_tracked && p.name != "k");

        let m_body = clone_tree(ast, m.body);
        if has_k {
            rewrite_resume_to_return(ast, m_body, line);
        }

        let rets = lookup_effect_rets(ast, effect_name, &m.name, inline_tyargs);
        let sf = new_function(fn_name.clone(), m_params, rets, Some(m_body), !is_top, line);
        let fid = ast.functions.len();
        ast.functions.push(sf);
        ast.ns_mut("")
            .function_map
            .entry(fn_name)
            .or_default()
            .push(fid);

        let fdecl = ast.new_node(NodeKind::FnDecl(fid), line);
        if is_top {
            ast.topdecls.push(fdecl);
        } else {
            block_stmts.push(fdecl);
        }
    }

    rewrite_effect_calls(ast, body_nid, effect_name, &op_map);

    if is_top {
        for sf_idx in 0..ast.functions.len() {
            if ast.functions[sf_idx]
                .effects
                .iter()
                .any(|e| e.name == effect_name)
                && let Some(f_body) = ast.functions[sf_idx].body
            {
                rewrite_effect_calls(ast, f_body, effect_name, &op_map);
            }
        }
        let body_kind = ast.nodes[body_nid].kind.clone();
        let body_end = ast.nodes[body_nid].end;
        ast.nodes[with_nid].kind = body_kind;
        ast.nodes[with_nid].end = body_end;
    } else {
        specialize_effectful_callees(ast, body_nid, effect_name, &op_map, &mut block_stmts, line);

        let mut tail = None;
        if let NodeKind::Block {
            ref stmts,
            tail: btail,
            ..
        } = ast.nodes[body_nid].kind
        {
            block_stmts.extend(stmts);
            tail = btail;
        } else {
            block_stmts.push(body_nid);
        }
        ast.nodes[with_nid].kind = NodeKind::Block {
            stmts: block_stmts,
            tail,
            broken_at: -1,
        };
    }
}

pub fn lower_effects(ast: &mut Ast) {
    if check_continuation_multi_shot(ast) || check_unhandled_effects(ast) {
        return;
    }

    let with_nodes: Vec<NodeId> = (0..ast.nodes.len())
        .filter(|&nid| matches!(ast.nodes[nid].kind, NodeKind::WithExpr { .. }))
        .collect();

    for nid in with_nodes {
        let (handler_name, handler_args, inline_tyargs, inline_members, body, line) = {
            let NodeKind::WithExpr {
                ref handler_name,
                ref handler_args,
                ref inline_tyargs,
                ref inline_members,
                body,
                ..
            } = ast.nodes[nid].kind
            else {
                continue;
            };
            (
                handler_name.clone(),
                handler_args.clone(),
                inline_tyargs.clone(),
                inline_members.clone(),
                body,
                ast.nodes[nid].line,
            )
        };

        if handler_name == "Check" {
            lower_check_handler(ast, nid, &inline_members, body, line);
        } else if let Some(hid) = ast.handlers.iter().position(|h| h.name == handler_name) {
            lower_named_handler(ast, nid, hid, &handler_args, body, line);
        } else {
            lower_inline_handler(
                ast,
                nid,
                &handler_name,
                &inline_tyargs,
                &inline_members,
                body,
                line,
            );
        }
    }

    for sf in &mut ast.functions {
        sf.effects.clear();
        sf.has_effect_row = false;
    }
    ast.topdecls.retain(|&n| {
        !matches!(
            ast.nodes[n].kind,
            NodeKind::EffectDecl(_) | NodeKind::HandlerDecl(_)
        )
    });
}
