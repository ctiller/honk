use crate::ast::*;
use crate::token::{ArrayKind, TType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loc {
    Any,
    HoldsOut,
    Out,
}

#[derive(Debug, Clone, Copy)]
pub struct Tail {
    pub call: NodeId,
    pub e: Option<NodeId>,
    pub op: TType,
}

impl Default for Tail {
    fn default() -> Self {
        Self {
            call: 0,
            e: None,
            op: TType::Eof,
        }
    }
}

pub fn assoc_op(op: TType) -> Option<(TType, i64)> {
    match op {
        TType::Plus => Some((TType::PlusEq, 0)),
        TType::Mul => Some((TType::MulEq, 1)),
        TType::BitAnd => Some((TType::AndEq, -1)),
        TType::BitOr => Some((TType::OrEq, 0)),
        TType::Xor => Some((TType::XorEq, 0)),
        _ => None,
    }
}

pub fn compound_base(comp: TType) -> Option<TType> {
    [
        TType::Plus,
        TType::Mul,
        TType::BitAnd,
        TType::BitOr,
        TType::Xor,
    ]
    .into_iter()
    .find(|&op| assoc_op(op).is_some_and(|(c, _)| c == comp))
}

pub fn resz_type(ast: &Ast, ty: TypeId) -> bool {
    let resz = |c| c == SizeClass::Resizable;
    match &ast.types[ty].kind {
        TypeKind::Array { akind, .. } => *akind != ArrayKind::Fixed,
        TypeKind::Struct { inst, .. } => inst.is_none_or(|i| resz(ast.structinsts[i].sclass)),
        TypeKind::Enum { varmode, inst, .. } => {
            *varmode && inst.is_none_or(|i| resz(ast.enuminsts[i].var_class))
        }
        TypeKind::Variant { adt, .. } => resz_type(ast, *adt),
        _ => false,
    }
}

pub fn diverges(ast: &Ast, n: NodeId) -> bool {
    crate::optimize::Optimizer::jumps(ast, n)
        || matches!(&ast.nodes[n].kind, NodeKind::Block { stmts, tail: None, .. } if stmts.last().is_some_and(|&l| diverges(ast, l)))
}
