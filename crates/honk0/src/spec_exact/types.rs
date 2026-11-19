//! The types spec code's values have, and the nodes it is rebuilt from.

use super::*;

pub(super) fn st_of(ast: &Ast, t: TypeId) -> St {
    let mut t = t;
    loop {
        match &ast.types[t].kind {
            TypeKind::Refined { base, .. } => t = *base,
            TypeKind::Ref { sub, .. } if is_scalar(ast, *sub) => t = *sub,
            _ => break,
        }
    }
    match spec_type(ast, t) {
        Some(SpecTy::Int) => return St::Int,
        Some(SpecTy::Nat) => return St::Nat,
        Some(SpecTy::Real) => return St::Real,
        None => {}
    }
    match ast.types[t].kind {
        TypeKind::PrimInt(s) => St::M(s),
        TypeKind::PrimFloat { is_f32 } => St::F(is_f32),
        TypeKind::PrimBool => St::Bool,
        TypeKind::Generic { .. } | TypeKind::Unresolved { .. } | TypeKind::Void => St::Unknown,
        _ => St::Agg(t),
    }
}

pub(super) fn is_scalar(ast: &Ast, t: TypeId) -> bool {
    matches!(
        ast.types[t].kind,
        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool
    ) || spec_type(ast, t).is_some()
}

/// Whether type t names a spec type anywhere.
pub(super) fn holds_spec(ast: &Ast, t: TypeId, depth: usize) -> bool {
    if depth > 50 {
        return false;
    }
    if spec_type(ast, t).is_some() {
        return true;
    }
    match &ast.types[t].kind {
        TypeKind::Array { sub, .. }
        | TypeKind::Slice { sub }
        | TypeKind::Ref { sub, .. }
        | TypeKind::Refined { base: sub, .. } => holds_spec(ast, *sub, depth + 1),
        TypeKind::Struct { args, .. } | TypeKind::Enum { args, .. } => {
            args.iter().any(|&a| holds_spec(ast, a, depth + 1))
        }
        _ => false,
    }
}

/// Type t with each spec type a handle's u64; only arrays hold one.
pub(super) fn map_type(ast: &mut Ast, t: TypeId) -> Fail<TypeId> {
    if spec_type(ast, t).is_some() {
        return Ok(ast.int_types[IntStorage::U64 as usize]);
    }
    if !holds_spec(ast, t, 0) {
        return Ok(t);
    }
    match ast.types[t].kind.clone() {
        TypeKind::Array {
            akind,
            sub,
            size_expr,
            len_storage,
            size,
        } => {
            let sub = map_type(ast, sub)?;
            let mut te = ast.types[t].clone();
            te.kind = TypeKind::Array {
                akind,
                sub,
                size_expr,
                len_storage,
                size,
            };
            te.detail_id = ast.alloc_detail_id();
            ast.types.push(te);
            Ok(ast.types.len() - 1)
        }
        TypeKind::Refined { base, .. } => map_type(ast, base),
        _ => Err(()),
    }
}

pub(super) fn line_of(ast: &Ast, id: NodeId) -> Line {
    ast.nodes[id].line
}

pub(super) fn new(ast: &mut Ast, kind: NodeKind, line: Line) -> NodeId {
    let id = ast.new_node(kind, line);
    ast.nodes[id].end = line;
    id
}

pub(super) fn int_lit(ast: &mut Ast, v: i64, line: Line) -> NodeId {
    new(
        ast,
        NodeKind::IntLit {
            val: v,
            attr: String::new(),
            is_uns: false,
        },
        line,
    )
}

pub(super) fn binary(ast: &mut Ast, op: TType, lhs: NodeId, rhs: NodeId, line: Line) -> NodeId {
    new(ast, NodeKind::Binary { op, lhs, rhs }, line)
}

pub(super) fn cast(ast: &mut Ast, expr: NodeId, ty: TypeId, unchecked: bool, line: Line) -> NodeId {
    new(
        ast,
        NodeKind::AsCast {
            expr,
            ty,
            unchecked,
        },
        line,
    )
}

/// A CInt's value: a literal, maybe negated.
pub(super) fn const_int(ast: &Ast, id: NodeId) -> Option<i128> {
    match &ast.nodes[id].kind {
        NodeKind::IntLit { val, is_uns, .. } => Some(if *is_uns {
            *val as u64 as i128
        } else {
            *val as i128
        }),
        NodeKind::Unary {
            op: TType::Minus,
            expr,
        } => const_int(ast, *expr).map(|v| -v),
        _ => None,
    }
}

pub(super) fn is_cmp(op: TType) -> bool {
    matches!(
        op,
        TType::Eq | TType::Neq | TType::Lt | TType::Gt | TType::LtEq | TType::GtEq
    )
}

pub(super) fn as_block(ast: &mut Ast, n: NodeId) -> NodeId {
    if matches!(
        ast.nodes[n].kind,
        NodeKind::Block { .. } | NodeKind::IfExpr { .. }
    ) {
        return n;
    }
    let line = line_of(ast, n);
    new(
        ast,
        NodeKind::Block {
            stmts: vec![],
            tail: Some(n),
            broken_at: -1,
        },
        line,
    )
}

pub(super) fn is_contract_block(ast: &Ast, b: NodeId) -> bool {
    let NodeKind::Block { stmts, tail, .. } = &ast.nodes[b].kind else {
        return false;
    };
    stmts.len() == 1
        && tail.is_none()
        && matches!(&ast.nodes[stmts[0]].kind, NodeKind::Call { callee, .. }
            if matches!(&ast.nodes[*callee].kind, NodeKind::Ident { name, .. } if name == "\u{1f}contract"))
}

pub(super) fn flt_text(ast: &Ast, id: NodeId) -> Option<String> {
    match &ast.nodes[id].kind {
        NodeKind::FltLit { attr, val } => Some(if attr.is_empty() {
            format!("{val:e}")
        } else {
            attr.clone()
        }),
        NodeKind::Unary {
            op: TType::Minus,
            expr,
        } => flt_text(ast, *expr).map(|t| format!("-{t}")),
        _ => None,
    }
}

pub(super) fn find_spec(ast: &Ast, leaf: &str, ns: &str) -> Option<FnId> {
    let mut found = None;
    for (f, sf) in ast.functions.iter().enumerate() {
        if sf.is_spec && !sf.is_proof && sf.name == leaf && sf.body.is_some() && !sf.is_nested {
            if sf.ns == ns {
                return Some(f);
            }
            if sf.ns.is_empty() {
                found = Some(f);
            }
        }
    }
    found
}

pub(super) fn global_st(ast: &Ast, name: &str, ns: &str) -> St {
    let Some(g) = ast.lookup_global(name, ns) else {
        return St::Unknown;
    };
    match &ast.nodes[g].kind {
        NodeKind::VarDecl { ty: Some(t), .. } => st_of(ast, *t),
        _ => St::Unknown,
    }
}

pub(super) fn field_st(ast: &Ast, t: TypeId, name: &str) -> St {
    let mut t = t;
    while let Some(s) = ast.types[t].ref_sub() {
        t = s;
    }
    match &ast.types[t].kind {
        TypeKind::Struct { st, args, .. } if args.is_empty() => (ast.structs[*st].fields.iter())
            .find(|f| f.name == name)
            .and_then(|f| f.ty)
            .map_or(St::Unknown, |ft| st_of(ast, ft)),
        TypeKind::Array { .. } | TypeKind::Slice { .. } if name == "len" || name == "cap" => {
            St::M(IntStorage::I64)
        }
        _ => St::Unknown,
    }
}

pub(super) fn elem_st(ast: &Ast, t: TypeId) -> St {
    let mut t = t;
    while let Some(s) = ast.types[t].ref_sub() {
        t = s;
    }
    match &ast.types[t].kind {
        TypeKind::Array { sub, .. } | TypeKind::Slice { sub } => st_of(ast, *sub),
        _ => St::Unknown,
    }
}

/// An executable expression's type where it is plain.
pub(super) fn infer(ast: &Ast, id: NodeId, env: &Env) -> St {
    match &ast.nodes[id].kind {
        NodeKind::IntLit { is_uns, .. } => St::M(if *is_uns {
            IntStorage::U64
        } else {
            IntStorage::I64
        }),
        NodeKind::FltLit { .. } => St::F(false),
        NodeKind::BoolLit(_) => St::Bool,
        NodeKind::Ident { name, ns } if ns.is_empty() => env.get(name),
        NodeKind::AsCast { ty, .. } => st_of(ast, *ty),
        NodeKind::Unary { op: TType::Not, .. } => St::Bool,
        NodeKind::Unary { expr, .. } => infer(ast, *expr, env),
        NodeKind::Binary { op, lhs, rhs } => {
            if is_cmp(*op) || matches!(op, TType::AndAnd | TType::OrOr) {
                return St::Bool;
            }
            let (a, b) = (infer(ast, *lhs, env), infer(ast, *rhs, env));
            if a == b { a } else { St::Unknown }
        }
        NodeKind::Call { callee, tyargs, .. } if tyargs.is_empty() => {
            if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                match ast.lookup_functions(name, ns) {
                    [f] if !ast.functions[*f].is_generic() => {
                        match ast.functions[*f].rets.as_slice() {
                            [t] => st_of(ast, *t),
                            _ => St::Unknown,
                        }
                    }
                    _ => St::Unknown,
                }
            } else {
                St::Unknown
            }
        }
        _ => St::Unknown,
    }
}

/// Whether the exact meaning of id may differ from its machine one: it does
/// integer arithmetic, compares integers of different types or a constant
/// beyond a type's range, mixes a float with an integer, or names a spec
/// value or function.
pub(super) fn needs_exact(ast: &Ast, id: NodeId, env: &Env) -> bool {
    let mut found = false;
    scan(ast, id, env, &mut found);
    found
}

pub(super) fn scan(ast: &Ast, id: NodeId, env: &Env, found: &mut bool) {
    if *found {
        return;
    }
    match &ast.nodes[id].kind {
        NodeKind::Binary { op, .. } if !matches!(op, TType::AndAnd | TType::OrOr) => {
            *found = true;
            return;
        }
        NodeKind::Unary {
            op: TType::Minus | TType::BitNot,
            expr,
        } if !matches!(
            ast.nodes[*expr].kind,
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. }
        ) =>
        {
            *found = true;
            return;
        }
        NodeKind::AsCast { ty, .. } if st_of(ast, *ty).exact() => {
            *found = true;
            return;
        }
        NodeKind::Ident { name, ns } if ns.is_empty() && env.get(name).exact() => {
            *found = true;
            return;
        }
        NodeKind::Call { callee, .. } => {
            if let NodeKind::Ident { name, ns } = &ast.nodes[*callee].kind {
                let (leaf, q, _) = split_name(name, ns);
                if find_spec(ast, leaf, q).is_some() {
                    *found = true;
                    return;
                }
            }
        }
        NodeKind::FnDecl(_) | NodeKind::FunVal { .. } => return,
        _ => {}
    }
    children(ast, id, |c| scan(ast, c, env, found));
}
