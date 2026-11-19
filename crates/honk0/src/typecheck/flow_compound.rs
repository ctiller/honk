use crate::ast::types::int_storage_name;
use crate::ast::*;
use crate::token::{IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn compound_assign(&mut self, a: NodeId, st: TypeId, writable: bool) {
        if !writable {
            self.error(
                a,
                "cannot assign through this path (const, or a read-only instantiation, §9.5)",
            );
        }
        let (op, rhs) = match &self.ast.nodes[a].kind {
            NodeKind::Assign { op, rhs, .. } => (*op, *rhs),
            _ => unreachable!(),
        };
        let isbit = op == TType::AndEq || op == TType::OrEq || op == TType::XorEq;
        let isshift = op == TType::ShlEq || op == TType::ShrEq;
        if self.ast.types[st].is_index_t() {
            self.no_index_update(a, op.name(), st);
        }
        let loaded_st = self.load_type(st);
        let mut rhs_mut = rhs;
        if matches!(self.ast.types[st].kind, TypeKind::PrimInt(is) if is != IntStorage::Varint)
            && isshift
        {
            self.check_int_any(rhs);
        } else if matches!(self.ast.types[st].kind, TypeKind::PrimInt(is) if is != IntStorage::Varint)
            || (matches!(self.ast.types[st].kind, TypeKind::PrimFloat { .. }) && !isbit && !isshift)
        {
            self.check_value(&mut rhs_mut, Some(st), true, false, false);
            if let NodeKind::Assign { ref mut rhs, .. } = self.ast.nodes[a].kind {
                *rhs = rhs_mut;
            }
        } else if !isbit && !isshift && self.elementwise_ok(st) {
            let rv = self.operand(rhs);
            self.no_untyped_empty_array(&rv, rhs, op.name());
            let rt = self.load_type(rv.ty.unwrap());
            if (op == TType::MulEq || op == TType::DivEq)
                && (self.is_int_t(rt)
                    || matches!(self.ast.types[rt].kind, TypeKind::PrimFloat { .. }))
                && let Some(scalar) = self.elementwise_scalar_type(st)
            {
                let mut fitted = rv.clone();
                self.must_fit(&mut fitted, rhs, scalar);
                self.retype_operand(&mut rhs_mut, &mut fitted, scalar);
                if let NodeKind::Assign { ref mut rhs, .. } = self.ast.nodes[a].kind {
                    *rhs = rhs_mut;
                }
                return;
            }
            if !self.type_eq(loaded_st, rt) {
                let op_name = op.name();
                let ts = self.type_str(st);
                let rts = self.type_str(rt);
                self.error(
                    a,
                    format!("operator {op_name} cannot be applied to {ts} and {rts}"),
                );
            }
        } else if matches!(
            self.ast.types[st].kind,
            TypeKind::PrimInt(IntStorage::Varint)
        ) {
            self.error(a, "varint fields are written only at construction (§3.6)");
        } else {
            let op_name = op.name();
            let ts = self.type_str(st);
            let message = format!("operator {op_name} cannot be applied to {ts}");
            if isbit {
                self.error_line(self.ast.nodes[a].line, message);
            }
            self.error(a, message);
        }
    }

    pub fn check_inc_dec(&mut self, x: NodeId) {
        let (op, lhs) = match &self.ast.nodes[x].kind {
            NodeKind::IncDec { op, lhs } => (*op, *lhs),
            _ => unreachable!(),
        };
        let mut lv = self.check_lvalue(lhs);
        let mut st = lv.ty.unwrap();
        let mut writable = self.whole_writable(&lv);
        if self.is_plain_ref(st) {
            st = match self.ast.types[st].kind {
                TypeKind::Ref { sub, .. } => sub,
                _ => unreachable!(),
            };
            writable = self.pointee_writable(&mut lv, x);
        } else {
            self.no_copy_write(x, &lv);
            self.no_let_assign(x, &lv);
            if let Some(vd) = lv.var {
                self.require_assigned(vd, x);
            }
        }
        if !writable {
            self.error(
                x,
                "cannot modify through this path (const, or a read-only instantiation, §9.5)",
            );
        }
        if !self.is_int_t(st) {
            let op_name = op.name();
            let ts = self.type_str(st);
            self.error(x, format!("{op_name} requires an integer lvalue, got {ts}"));
        }
        if self.ast.types[st].is_index_t() {
            self.no_index_update(x, op.name(), st);
        }
    }

    pub fn no_index_update(&mut self, at: NodeId, op: &str, st: TypeId) -> ! {
        let ts = self.type_str(st);
        let is_name = match self.ast.types[st].kind {
            TypeKind::PrimInt(is) => int_storage_name(is),
            _ => unreachable!(),
        };
        self.error(
            at,
            format!("{op} cannot update a {ts}: what it computes is a plain {is_name}; compute it, then convert it back with `as {ts}` (§3.11)"),
        );
    }
}
