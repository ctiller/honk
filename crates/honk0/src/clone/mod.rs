pub mod walk;
pub use walk::*;

use std::collections::HashMap;

use crate::ast::*;
use crate::diag::Line;

#[derive(Debug, Clone)]
pub struct ExpansionArg {
    pub binding: usize,
    pub value: Option<NodeId>,
    pub ty: Option<TypeId>,
    pub owner: Option<TypeId>,
    pub field: String,
    pub variant: String,
}

pub struct ExpansionClone {
    pub args: Vec<ExpansionArg>,
    pub functions: HashMap<FnId, FnId>,
    pub trace: String,
    pub size: usize,
    pub max_nodes: usize,
    pub pending_error: Option<(Line, String)>,
    pub error: Option<Box<dyn FnMut(Line, String)>>,
}

impl ExpansionClone {
    pub const MAX_NODES: usize = 100_000;
    pub fn new(trace: String) -> Self {
        Self {
            args: Vec::new(),
            functions: HashMap::new(),
            trace,
            size: 0,
            max_nodes: Self::MAX_NODES,
            pending_error: None,
            error: None,
        }
    }
    pub fn find(&self, id: usize) -> Option<&ExpansionArg> {
        self.args.iter().find(|a| a.binding == id)
    }
    pub fn report_error(&mut self, line: Line, msg: String) {
        if self.pending_error.is_none() {
            self.pending_error = Some((line, msg.clone()));
        }
        if let Some(err) = &mut self.error {
            err(line, msg);
        }
    }
}

pub fn origin_of(ast: &Ast, id: NodeId) -> NodeId {
    ast.nodes[id].origin.unwrap_or(id)
}

pub fn is_default_arg(node: &Node, i: usize) -> bool {
    node.call_info.as_ref().is_some_and(|info| {
        info.n_defaults > 0 && i >= info.first_default && i < info.first_default + info.n_defaults
    })
}

pub fn clone_tree(ast: &mut Ast, id: NodeId) -> NodeId {
    clone_node(ast, id, &mut None)
}

/// A copy of function `f`, as an expansion copies it: the copy's FnDecl node
/// (at `line`) and the copy.
pub fn clone_fn(ast: &mut Ast, f: FnId, line: Line) -> (NodeId, FnId) {
    let (node, function, _) = clone_fn_mapped(ast, f, line);
    (node, function)
}

/// A whole function copy and the identities of every declaration it copied.
pub fn clone_fn_mapped(ast: &mut Ast, f: FnId, line: Line) -> (NodeId, FnId, HashMap<FnId, FnId>) {
    let decl = ast.new_node(NodeKind::FnDecl(f), line);
    let mut ctx = ExpansionClone::new(String::new());
    // A whole function is copied, however large: past `const for`'s limit,
    // cloning would stop and share the rest with the original.
    ctx.max_nodes = usize::MAX;
    let copied = clone_node(ast, decl, &mut Some(&mut ctx));
    match ast.nodes[copied].kind {
        NodeKind::FnDecl(c) => (copied, c, ctx.functions),
        _ => unreachable!("a FnDecl clones to a FnDecl"),
    }
}

pub fn clone_field_init(
    ast: &mut Ast,
    fi: &FieldInit,
    exp: &mut Option<&mut ExpansionClone>,
) -> FieldInit {
    let mut out = fi.clone();
    out.val = clone_node(ast, fi.val, exp);
    if let Some(ctx) = exp.as_deref_mut()
        && let Some(a) = ctx.find(fi.expansion_binding)
    {
        out.name = a.field.clone();
        out.accessor_owner = a.owner;
        out.expansion_binding = 0;
    }
    out
}

pub fn clone_arm(ast: &mut Ast, arm: &MatchArm, exp: &mut Option<&mut ExpansionClone>) -> MatchArm {
    let mut a = arm.clone();
    a.expansion = arm.expansion.map(|e| clone_node(ast, e, exp));
    if let Some(pat) = &mut a.pat {
        for pi in &mut pat.items {
            let lo_id = pi.lo;
            let lo_node = &ast.nodes[lo_id];
            let (lo_line, lo_end, lo_orig, lo_binding) = (
                lo_node.line,
                lo_node.end,
                origin_of(ast, lo_id),
                lo_node.expansion_binding,
            );
            let mut replaced = false;
            if matches!(lo_node.kind, NodeKind::Ident { .. })
                && let Some(ctx) = exp.as_deref_mut()
                && let Some(arg) = ctx.find(lo_binding).filter(|a| !a.variant.is_empty())
            {
                let variant_owner = arg.ty.and_then(|at| match ast.types[at].kind {
                    TypeKind::Variant { adt, .. } => Some(adt),
                    _ => None,
                });
                let nid = ast.new_node(
                    NodeKind::Ident {
                        name: arg.variant.clone(),
                        ns: String::new(),
                    },
                    lo_line,
                );
                ast.nodes[nid].end = lo_end;
                ast.nodes[nid].origin = Some(lo_orig);
                ast.nodes[nid].expansion_trace = ctx.trace.clone().into();
                pi.lo = nid;
                pi.variant_owner = variant_owner;
                replaced = true;
            }
            if !replaced {
                pi.lo = clone_node(ast, lo_id, exp);
            }
            pi.hi = pi.hi.map(|h| clone_node(ast, h, exp));
        }
    }
    a.body = arm.body.map(|b| clone_node(ast, b, exp));
    a
}

pub fn clone_expansion_type(
    ast: &mut Ast,
    tid: TypeId,
    exp: &mut Option<&mut ExpansionClone>,
) -> TypeId {
    let Some(ctx) = exp.as_deref_mut() else {
        return tid;
    };
    if let TypeKind::Generic {
        name,
        args,
        varmode,
        expansion_binding,
        ..
    } = &ast.types[tid].kind
        && let Some(a) = ctx.find(*expansion_binding)
    {
        let make_invalid = |ast: &mut Ast, msg: String| -> TypeId {
            let mut n = ast.types[tid].clone();
            if let TypeKind::Generic {
                expansion_binding,
                expansion_error,
                ..
            } = &mut n.kind
            {
                *expansion_binding = 0;
                *expansion_error = msg;
            }
            n.detail_id = ast.alloc_detail_id();
            n.twin = None;
            let nid = ast.types.len();
            ast.types.push(n);
            nid
        };
        let Some(a_ty) = a.ty else {
            return make_invalid(ast, format!("const for binding {name} is not a type"));
        };
        if !args.is_empty() {
            return make_invalid(ast, "const for type binding takes no type arguments".into());
        }
        let mut b = a_ty;
        if *varmode {
            let TypeKind::Enum {
                en,
                args: enum_args,
                ..
            } = &ast.types[b].kind
            else {
                return make_invalid(ast, "variable mode (..) requires an ADT type".into());
            };
            let (en, enum_args, line) = (*en, enum_args.clone(), ast.types[tid].line);
            b = ast.enum_of(en, enum_args, true, line);
        }
        return if ast.types[tid].cq {
            ast.const_of(b)
        } else {
            b
        };
    }

    let mut new_te = ast.types[tid].clone();
    match &mut new_te.kind {
        TypeKind::Generic { args, .. } | TypeKind::Unresolved { args, .. } => {
            for t in args {
                *t = clone_expansion_type(ast, *t, exp);
            }
        }
        TypeKind::Struct { args, inst, .. } | TypeKind::Enum { args, inst, .. } => {
            *inst = None;
            for t in args {
                *t = clone_expansion_type(ast, *t, exp);
            }
        }
        TypeKind::Array {
            sub,
            size_expr,
            size,
            ..
        } => {
            *sub = clone_expansion_type(ast, *sub, exp);
            let new_se = size_expr.map(|e| clone_node(ast, e, exp));
            if new_se.is_some() {
                *size = -1;
            }
            *size_expr = new_se;
        }
        TypeKind::Slice { sub } | TypeKind::Ref { sub, .. } => {
            *sub = clone_expansion_type(ast, *sub, exp);
        }
        TypeKind::Variant { adt, .. } => {
            *adt = clone_expansion_type(ast, *adt, exp);
        }
        TypeKind::Fn { args, rets, .. } => {
            for t in args {
                *t = clone_expansion_type(ast, *t, exp);
            }
            for t in rets {
                *t = clone_expansion_type(ast, *t, exp);
            }
        }
        // Refinements are erased before any expansion (erase_proofs).
        _ => return tid,
    }

    new_te.detail_id = ast.alloc_detail_id();
    new_te.twin = None;
    let nid = ast.types.len();
    ast.types.push(new_te);
    nid
}

fn clone_fn_decl(ast: &mut Ast, sf: FnId, exp: &mut Option<&mut ExpansionClone>) -> NodeKind {
    let Some(ctx) = exp.as_deref_mut() else {
        return NodeKind::FnDecl(sf);
    };
    let copy = ast.functions[sf].clone();
    let copy_id = ast.functions.len();
    ast.functions.push(copy);
    let source = ast.surface.function_sources.get(&sf).copied().unwrap_or(sf);
    ast.surface.function_sources.insert(copy_id, source);
    ctx.functions.insert(sf, copy_id);
    if let Some(outer) = ast.functions[copy_id].outer
        && let Some(&new_outer) = ctx.functions.get(&outer)
    {
        ast.functions[copy_id].outer = Some(new_outer);
    }
    ast.functions[copy_id].specs.clear();
    for i in 0..ast.functions[copy_id].generics.len() {
        let b = ast.functions[copy_id].generics[i]
            .bound
            .map(|b| clone_expansion_type(ast, b, exp));
        ast.functions[copy_id].generics[i].bound = b;
    }
    for i in 0..ast.functions[copy_id].params.len() {
        let ty = ast.functions[copy_id].params[i]
            .ty
            .map(|t| clone_expansion_type(ast, t, exp));
        let dv = ast.functions[copy_id].params[i]
            .default_val
            .map(|d| clone_node(ast, d, exp));
        ast.functions[copy_id].params[i].ty = ty;
        ast.functions[copy_id].params[i].default_val = dv;
    }
    for i in 0..ast.functions[copy_id].rets.len() {
        let t = clone_expansion_type(ast, ast.functions[copy_id].rets[i], exp);
        ast.functions[copy_id].rets[i] = t;
    }
    let body = ast.functions[copy_id].body.map(|b| clone_node(ast, b, exp));
    ast.functions[copy_id].body = body;
    NodeKind::FnDecl(copy_id)
}

fn clone_node_kind(ast: &mut Ast, id: NodeId, exp: &mut Option<&mut ExpansionClone>) -> NodeKind {
    let mut kind = ast.nodes[id].kind.clone();
    match &mut kind {
        NodeKind::IntLit { .. }
        | NodeKind::FltLit { .. }
        | NodeKind::StrLit { .. }
        | NodeKind::BoolLit(_)
        | NodeKind::NullLit
        | NodeKind::SelfRef
        | NodeKind::Ident { .. }
        | NodeKind::Continue
        | NodeKind::StructDecl(_)
        | NodeKind::EnumDecl(_)
        | NodeKind::AliasDecl(_)
        | NodeKind::EffectDecl(_)
        | NodeKind::HandlerDecl(_)
        | NodeKind::RevealStmt { .. } => {}
        NodeKind::ArrayLit {
            elems,
            fill_val,
            fill_count,
            cap_expr,
        } => {
            for e in elems {
                *e = clone_node(ast, *e, exp);
            }
            *fill_val = fill_val.map(|n| clone_node(ast, n, exp));
            *fill_count = fill_count.map(|n| clone_node(ast, n, exp));
            *cap_expr = cap_expr.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::StructLit { ty, inits, .. } => {
            *ty = clone_expansion_type(ast, *ty, exp);
            for fi in inits {
                *fi = clone_field_init(ast, fi, exp);
            }
        }
        NodeKind::Unary { expr, .. } => *expr = clone_node(ast, *expr, exp),
        NodeKind::Binary { lhs, rhs, .. } => {
            *lhs = clone_node(ast, *lhs, exp);
            *rhs = clone_node(ast, *rhs, exp);
        }
        NodeKind::Dot { obj, .. } => *obj = clone_node(ast, *obj, exp),
        NodeKind::Call {
            callee,
            tyargs,
            args,
            trailing,
        } => {
            *callee = clone_node(ast, *callee, exp);
            for t in tyargs {
                *t = clone_expansion_type(ast, *t, exp);
            }
            let old_args = std::mem::take(args);
            for (i, arg) in old_args.into_iter().enumerate() {
                if !is_default_arg(&ast.nodes[id], i) {
                    args.push(clone_node(ast, arg, exp));
                }
            }
            *trailing = trailing.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::Index { obj, idx } => {
            *obj = clone_node(ast, *obj, exp);
            *idx = clone_node(ast, *idx, exp);
        }
        NodeKind::SliceExpr { obj, lo, hi, .. } => {
            *obj = clone_node(ast, *obj, exp);
            *lo = lo.map(|n| clone_node(ast, n, exp));
            *hi = hi.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::AsCast { expr, ty, .. } => {
            *expr = clone_node(ast, *expr, exp);
            *ty = clone_expansion_type(ast, *ty, exp);
        }
        NodeKind::RangeExpr { lo, hi } => {
            *lo = clone_node(ast, *lo, exp);
            *hi = clone_node(ast, *hi, exp);
        }
        NodeKind::Block { stmts, tail, .. } => {
            for s in stmts {
                *s = clone_node(ast, *s, exp);
            }
            *tail = tail.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::EarlyBlock(body) | NodeKind::LoopExpr { body } | NodeKind::Defer(body) => {
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::IfExpr {
            cond,
            then_b,
            else_b,
        } => {
            *else_b = else_b.map(|n| clone_node(ast, n, exp));
            *then_b = clone_node(ast, *then_b, exp);
            *cond = clone_node(ast, *cond, exp);
        }
        NodeKind::MatchExpr { scrutinee, arms } => {
            *scrutinee = clone_node(ast, *scrutinee, exp);
            for a in arms {
                *a = clone_arm(ast, a, exp);
            }
        }
        NodeKind::While { cond, body } => {
            *cond = clone_node(ast, *cond, exp);
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::ForLoop {
            var_type,
            idx_type,
            iter,
            body,
            ..
        } => {
            *var_type = var_type.map(|t| clone_expansion_type(ast, t, exp));
            *idx_type = idx_type.map(|t| clone_expansion_type(ast, t, exp));
            *iter = clone_node(ast, *iter, exp);
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::ConstFor {
            constants,
            types,
            inits,
            arms,
            body,
            ..
        } => {
            for c in constants {
                *c = clone_node(ast, *c, exp);
            }
            for t in types {
                *t = clone_expansion_type(ast, *t, exp);
            }
            for fi in inits {
                *fi = clone_field_init(ast, fi, exp);
            }
            for a in arms {
                *a = clone_arm(ast, a, exp);
            }
            *body = body.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::Return { vals, .. } => {
            for v in vals {
                *v = clone_node(ast, *v, exp);
            }
        }
        NodeKind::Break(val) => *val = val.map(|n| clone_node(ast, n, exp)),
        NodeKind::InlineBlock {
            sf: _,
            spec: _,
            body,
        } => {
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::FunVal { params, body, .. } => {
            for p in params {
                p.ty = p.ty.map(|t| clone_expansion_type(ast, t, exp));
                p.default_val = p.default_val.map(|n| clone_node(ast, n, exp));
            }
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::VarDecl { ty, inits, .. } => {
            *ty = ty.map(|t| clone_expansion_type(ast, t, exp));
            for i in inits {
                *i = clone_node(ast, *i, exp);
            }
        }
        NodeKind::Assign { lhs, rhs, .. } => {
            *lhs = clone_node(ast, *lhs, exp);
            *rhs = clone_node(ast, *rhs, exp);
        }
        NodeKind::IncDec { lhs, .. } => *lhs = clone_node(ast, *lhs, exp),
        NodeKind::FnDecl(sf) => return clone_fn_decl(ast, *sf, exp),
        NodeKind::WithExpr {
            handler_args,
            inline_tyargs,
            inline_members,
            body,
            ..
        } => {
            for a in handler_args {
                *a = clone_node(ast, *a, exp);
            }
            for t in inline_tyargs {
                *t = clone_expansion_type(ast, *t, exp);
            }
            for m in inline_members {
                for p in &mut m.params {
                    p.ty = p.ty.map(|t| clone_expansion_type(ast, t, exp));
                    p.default_val = p.default_val.map(|n| clone_node(ast, n, exp));
                }
                m.body = clone_node(ast, m.body, exp);
            }
            *body = clone_node(ast, *body, exp);
        }
        NodeKind::ProofBy { expr, by_block } => {
            *expr = clone_node(ast, *expr, exp);
            *by_block = clone_node(ast, *by_block, exp);
        }
        NodeKind::AssertStmt { expr, by_block } => {
            *expr = clone_node(ast, *expr, exp);
            *by_block = by_block.map(|n| clone_node(ast, n, exp));
        }
        NodeKind::ContractStmt(contract) => {
            contract.expr = clone_node(ast, contract.expr, exp);
        }
        NodeKind::CalcStmt(steps) => {
            for step in steps {
                step.lhs = step.lhs.map(|n| clone_node(ast, n, exp));
                step.rhs = clone_node(ast, step.rhs, exp);
                step.by_block = step.by_block.map(|n| clone_node(ast, n, exp));
            }
        }
    }
    kind
}

pub fn clone_node(ast: &mut Ast, id: NodeId, exp: &mut Option<&mut ExpansionClone>) -> NodeId {
    if let Some(ctx) = exp.as_deref_mut() {
        if ctx.pending_error.is_some() {
            return id;
        }
        ctx.size += 1;
        if ctx.size > ctx.max_nodes {
            let line = ast.nodes[id].line;
            ctx.report_error(
                line,
                format!(
                    "const for expansion exceeds {} generated nodes",
                    ctx.max_nodes
                ),
            );
            return id;
        }
    }

    let ident_expansion = if let Some(ctx) = exp.as_deref_mut() {
        let node = &ast.nodes[id];
        if let NodeKind::Ident { name, ns } = &node.kind {
            ctx.find(node.expansion_binding)
                .map(|arg| (name.clone(), ns.clone(), arg.value, arg.variant.clone()))
        } else {
            None
        }
    } else {
        None
    };

    if let Some((name, ns, val_opt, variant)) = ident_expansion {
        let (line, end, orig) = (ast.nodes[id].line, ast.nodes[id].end, origin_of(ast, id));
        let trace = exp.as_ref().map(|c| c.trace.clone()).unwrap_or_default();
        let c = if let Some(val) = val_opt {
            let c = clone_node(ast, val, exp);
            ast.nodes[c].line = line;
            c
        } else {
            let err = if variant.is_empty() {
                format!("const for binding {name} is not a value (or a callable function)")
            } else {
                format!(
                    "const for binding {name} is the variant {variant}, which has a payload: construct it with {name} {{ ... }}"
                )
            };
            let c = ast.new_node(NodeKind::Ident { name, ns }, line);
            ast.nodes[c].expansion_error = err.into();
            c
        };
        ast.nodes[c].end = end;
        ast.nodes[c].origin = Some(orig);
        ast.nodes[c].expansion_trace = trace.into();
        return c;
    }

    let line = ast.nodes[id].line;
    let new_kind = clone_node_kind(ast, id, exp);
    let new_id = ast.new_node(new_kind, line);
    ast.nodes[new_id].global_scope = ast.nodes[id].global_scope;
    ast.nodes[new_id].const_size = ast.nodes[id].const_size;
    match &ast.nodes[new_id].kind {
        NodeKind::IntLit { .. } | NodeKind::FltLit { .. } => {
            ast.nodes[new_id].fixed_type = ast.nodes[id].fixed_type;
        }
        NodeKind::Ident { .. } => {
            ast.nodes[new_id].expansion_error = ast.nodes[id].expansion_error.clone();
        }
        NodeKind::StructLit { .. } => {
            ast.nodes[new_id].implicit = ast.nodes[id].implicit;
            ast.nodes[new_id].source_field_indices = ast.nodes[id].source_field_indices.clone();
        }
        NodeKind::Dot { .. } => ast.nodes[new_id].accessor_owner = ast.nodes[id].accessor_owner,
        NodeKind::Call { .. } | NodeKind::AsCast { .. } => {
            ast.nodes[new_id].implicit = ast.nodes[id].implicit;
            if ast.surface.fliterals.contains(&id) {
                ast.surface.fliterals.insert(new_id);
            }
        }
        NodeKind::SliceExpr { .. } => ast.nodes[new_id].cmp_view = ast.nodes[id].cmp_view,
        NodeKind::Block { .. } => {
            ast.nodes[new_id].expansion_boundary = ast.nodes[id].expansion_boundary;
            if ast.surface.stmt_evid.contains(&id) {
                ast.surface.stmt_evid.insert(new_id);
            }
        }
        NodeKind::VarDecl { .. } => ast.nodes[new_id].reusable = ast.nodes[id].reusable,
        NodeKind::ConstFor { .. } => ast.nodes[new_id].bindings = ast.nodes[id].bindings.clone(),
        _ => {}
    }

    let orig = origin_of(ast, id);
    let (end, binding) = (ast.nodes[id].end, ast.nodes[id].expansion_binding);
    let trace = if let Some(ctx) = exp.as_ref() {
        ctx.trace.clone()
    } else {
        ast.nodes[id].expansion_trace.to_string()
    };

    ast.nodes[new_id].cap_type = ast.nodes[id]
        .cap_type
        .map(|t| clone_expansion_type(ast, t, exp));
    if let Some(mut candidates) = ast.surface.bare_ops.get(&id).cloned() {
        for candidate in &mut candidates {
            candidate.args = candidate
                .args
                .iter()
                .map(|&t| clone_expansion_type(ast, t, exp))
                .collect();
        }
        ast.surface.bare_ops.insert(new_id, candidates);
    }
    if let Some(name) = ast.surface.written_callee.get(&id).cloned() {
        ast.surface.written_callee.insert(new_id, name);
    }
    if let Some(reads) = ast.surface.ghost_reads.get(&id).cloned() {
        ast.surface.ghost_reads.insert(new_id, reads);
    }
    ast.nodes[new_id].end = end;
    ast.nodes[new_id].origin = Some(orig);
    ast.nodes[new_id].expansion_binding = binding;
    ast.nodes[new_id].excl_at = ast.nodes[id].excl_at;
    ast.nodes[new_id].expansion_trace = trace.into();

    if let Some(ctx) = exp.as_deref_mut()
        && let NodeKind::Dot { name, .. } = &mut ast.nodes[new_id].kind
        && let Some(arg) = ctx.find(binding)
    {
        *name = arg.field.clone();
        let owner = arg.owner;
        ast.nodes[new_id].accessor_owner = owner;
        ast.nodes[new_id].expansion_binding = 0;
    }
    new_id
}
