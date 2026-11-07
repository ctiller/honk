use crate::ast::*;
use crate::builtins::{BF_PROPERTY, lookup_builtin, recv_kind_of};
use crate::token::{IntStorage, TType};

use super::state::*;

impl<'a> TypeCheck<'a> {
    pub fn check_unary(&mut self, n: NodeId) -> Val {
        self.ast.nodes[n].lit_float = false;
        self.ast.nodes[n].flex_int = false;
        self.forget_cast_alt(n);
        let (op, child) = match self.ast.nodes[n].kind {
            NodeKind::Unary { op, expr } => (op, expr),
            _ => unreachable!(),
        };
        if op == TType::BitAnd {
            return self.check_ref_of(n);
        }
        let v = self.operand(child);
        if op == TType::Not {
            let t = self.load_type(v.ty.unwrap());
            // `!` requires bool (§6.1); an optional is narrowed by `== null`.
            if !matches!(self.ast.types[t].kind, TypeKind::PrimBool) {
                let msg = format!("! requires bool, got {}", self.type_str(t));
                self.error(n, msg);
            }
            return Val {
                ty: Some(self.ast.bool_type),
                ..Default::default()
            };
        }
        let t = self.load_type(v.ty.unwrap());
        if is_opaque(&self.ast.types[t]) {
            return Val {
                ty: Some(t),
                ..Default::default()
            };
        }
        let r = self.numeric_unary(n, &v, false);
        self.judge_unary_cast(n, child, &r);
        r
    }

    pub fn check_binary(&mut self, n: NodeId) -> Val {
        self.ast.nodes[n].lit_float = false;
        self.ast.nodes[n].flex_int = false;
        self.forget_cast_alt(n);
        let (op, lhs, rhs) = match self.ast.nodes[n].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        if op == TType::DotEq || op == TType::DotNeq {
            return self.check_ref_identity(n);
        }
        if op == TType::AndAnd || op == TType::OrOr {
            return self.check_logical(n);
        }
        let mut lv = self.operand(lhs);
        let mut rv = self.operand(rhs);
        self.check_binary_result(n, &mut lv, &mut rv)
    }

    pub fn check_dot(&mut self, n: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let (obj, name, _ns, incomplete) = match &self.ast.nodes[n].kind {
            NodeKind::Dot {
                obj,
                name,
                ns,
                incomplete,
            } => (*obj, name.clone(), ns.clone(), *incomplete),
            _ => unreachable!(),
        };
        if incomplete {
            self.incomplete_dot(n);
        }
        if let NodeKind::Ident {
            name: id_name,
            ns: id_ns,
        } = self.ast.nodes[obj].kind.clone()
            && self.ast.nodes[obj].expansion_error.is_empty()
        {
            let mut fb = None;
            if self.lookup_var(&id_name, &id_ns, None).is_none()
                && self.lookup_type_param(&id_name, &mut fb).is_none()
                && fb.is_none()
                && let Some(en) = self.ast.lookup_enum(&id_name, &id_ns)
            {
                self.curdst = saved_dst;
                return self.check_variant_const(n, en);
            }
        }
        let mut ov = self.check_v(obj, None);
        if self.is_untyped_empty_array(ov.ty) {
            let suffix = format!(".{}", name);
            self.no_untyped_empty_array(&ov, obj, &suffix);
        }
        self.ast.nodes[obj].expr_type = ov.ty;
        let mut t = ov.ty.unwrap();
        if let TypeKind::Ref { optional, sub, .. } = self.ast.types[t].kind {
            if optional {
                self.error(
                    n,
                    "optional value must be narrowed (if/guard/assert) before use",
                );
            }
            t = sub;
            ov.clear_reads();
            ov.prov.reached = Some(self.load_type(t));
        }
        let accessor_owner = self.ast.nodes[n].accessor_owner;
        self.check_accessor_owner(n, accessor_owner, t, None, None);

        if let Some(bd) = lookup_builtin(&name)
            && (bd.flags & BF_PROPERTY) != 0
        {
            if (recv_kind_of(&self.ast.types[t]) & bd.recv) != 0 {
                self.ast.nodes[n].member = bd.kind as i32;
                let v = Val {
                    ty: Some(self.ast.int_types[IntStorage::I64 as usize]),
                    nonneg: true,
                    ..Default::default()
                };
                self.curdst = saved_dst;
                return v;
            }
            if matches!(
                self.ast.types[t].kind,
                TypeKind::Array { .. } | TypeKind::Slice { .. }
            ) {
                let msg = format!(".{} is not available on {}", name, self.type_str(t));
                self.error(n, msg);
            }
        }
        let mut lv = LVal::default();
        lv.ty = Some(t);
        lv.prov = ov.prov.clone();
        lv.intemp = self.temp_contents(&ov, &mut lv.contents);
        self.resolve_member_lvalue(&mut lv, n);
        if lv.intemp {
            self.no_rel_ref_temp_read(obj, t, lv.ty.unwrap());
        }
        let res = self.container_read(lv);
        self.curdst = saved_dst;
        res
    }

    pub fn check_index(&mut self, n: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let lv = self.check_lvalue(n);
        let res = self.container_read(lv);
        self.curdst = saved_dst;
        res
    }

    pub fn check_slice_expr(&mut self, n: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let (obj, lo, hi) = match self.ast.nodes[n].kind {
            NodeKind::SliceExpr { obj, lo, hi, .. } => (obj, lo, hi),
            _ => unreachable!(),
        };
        let cmp_view = self.ast.nodes[n].cmp_view;
        let mut lv = self.lvalue_base(obj, cmp_view);
        self.deref_lvalue(&mut lv, obj);
        self.slice_provenance(&mut lv, obj);
        let lv_ty = lv.ty.unwrap();
        let elem = match self.ast.types[lv_ty].kind {
            TypeKind::Slice { sub } => {
                if self.class_of(sub) != SizeClass::Fixed && (lo.is_some() || hi.is_some()) {
                    self.error(
                        n,
                        "slices of variable-size elements can only be re-sliced whole ([..])",
                    );
                }
                sub
            }
            TypeKind::Array { sub, .. } => {
                if self.class_of(sub) != SizeClass::Fixed && (lo.is_some() || hi.is_some()) {
                    self.error(
                        n,
                        "arrays of variable-size elements can only be sliced whole ([..])",
                    );
                }
                sub
            }
            _ => {
                let msg = format!("cannot slice a value of type {}", self.type_str(lv_ty));
                self.error(n, msg);
            }
        };
        if lv.intemp && !cmp_view {
            self.no_rel_ref_temp_read(obj, lv_ty, elem);
        }
        if let Some(lo_node) = lo {
            self.check_int_any(lo_node);
        }
        if let Some(hi_node) = hi {
            self.check_int_any(hi_node);
        }
        let line = self.ast.nodes[n].line;
        let mut v = Val::default();
        let slice_t = self.ast.slice_of(elem, line);
        v.prov = lv.prov.clone();
        v.prov.reusable = 0;
        if self.ast.types[lv_ty].cq {
            v.prov.writable = false;
        }
        self.ast.types[slice_t].cq = !v.prov.writable;
        v.ty = Some(slice_t);
        self.curdst = saved_dst;
        v
    }

    pub fn check_as_cast(&mut self, n: NodeId) -> Val {
        let saved_dst = std::mem::take(&mut self.curdst);
        let (child, ty, unchecked) = match self.ast.nodes[n].kind {
            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => (expr, ty, unchecked),
            _ => unreachable!(),
        };
        if self.ast.nodes[n].implicit {
            let res = self.operand(child);
            self.curdst = saved_dst;
            return res;
        }
        self.forget_cast_alt(n);
        let raw = self.check_v(child, None);
        let cv = self.decay_ref(&raw);
        self.ast.nodes[child].expr_type = cv.ty;
        let st = self.load_type(cv.ty.unwrap());
        if is_opaque(&self.ast.types[st]) {
            let subst_t = self.subst(ty);
            self.ast.nodes[n].to_type = Some(subst_t);
            let ov = Val {
                ty: Some(subst_t),
                ..Default::default()
            };
            self.curdst = saved_dst;
            return ov;
        }
        let is_int_src = matches!(self.ast.types[st].kind, TypeKind::PrimInt(_));
        let is_flt_src = matches!(self.ast.types[st].kind, TypeKind::PrimFloat { .. });
        if !is_int_src && !is_flt_src {
            let msg = format!("as requires a numeric source, got {}", self.type_str(st));
            self.error(n, msg);
        }
        let tt = self.subst(ty);
        if is_opaque(&self.ast.types[tt]) {
            self.ast.nodes[n].to_type = Some(tt);
            let ov = Val {
                ty: Some(tt),
                ..Default::default()
            };
            self.curdst = saved_dst;
            return ov;
        }
        if let TypeKind::PrimInt(IntStorage::Varint) = self.ast.types[tt].kind {
            self.error(
                n,
                "cannot cast to varint (varints are written at construction only)",
            );
        }
        let is_int_dest = matches!(self.ast.types[tt].kind, TypeKind::PrimInt(_));
        let is_flt_dest = matches!(self.ast.types[tt].kind, TypeKind::PrimFloat { .. });
        if !is_int_dest && !is_flt_dest {
            let msg = format!(
                "as can only convert between numeric types, not to {}",
                self.type_str(tt)
            );
            self.error(n, msg);
        }
        let v = Val {
            ty: Some(tt),
            ..Default::default()
        };
        self.ast.nodes[n].to_type = Some(tt);
        if self.ast.types[tt].ix.is_some() {
            if unchecked {
                let msg = format!(
                    "as! cannot make a {}: only the checked `as` converts into an index type (§3.11)",
                    self.type_str(tt)
                );
                self.error(n, msg);
            }
            if !is_int_src {
                let msg = format!(
                    "only an integer converts to {}, not {} (§3.11)",
                    self.type_str(tt),
                    self.type_str(st)
                );
                self.error(n, msg);
            }
            self.curdst = saved_dst;
            return v;
        }
        self.note_cast(n, &raw, &cv, &v);
        self.curdst = saved_dst;
        v
    }

    pub fn check_range_expr(&mut self, n: NodeId) -> Val {
        self.error(n, "range expressions are only valid in for headers");
    }

    pub fn check_const_for(&mut self, n: NodeId) -> Val {
        self.error(
            n,
            "const for is only valid in statement or constructor initializer lists",
        );
    }

    pub fn check_fun_val(&mut self, n: NodeId) -> Val {
        self.error(n, "function values can only be passed to calls (§7.6)");
    }

    pub fn check_block(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let onjoin = self.joinpath == Some(n);
        let v = self.check_block_val(n, expected, true);
        let v_copy = if onjoin { v } else { self.temp_copy(&v) };
        self.void_if_bottom(v_copy)
    }

    pub fn check_if_expr(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let v = self.check_join(n, expected, |tc, e| tc.check_if(n, e, true));
        self.void_if_bottom(v)
    }

    pub fn check_match_expr(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let v = self.check_join(n, expected, |tc, e| tc.check_match(n, e, true));
        self.void_if_bottom(v)
    }

    pub fn check_early_block_node(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let v = self.check_join(n, expected, |tc, e| tc.check_early_block(n, e, true));
        self.void_if_bottom(v)
    }

    pub fn check_while_node(&mut self, n: NodeId) -> Val {
        self.check_while(n);
        self.void_val()
    }

    pub fn check_loop_expr(&mut self, n: NodeId, expected: Option<TypeId>) -> Val {
        let v = self.check_join(n, expected, |tc, e| tc.check_loop(n, e, true));
        self.void_if_bottom(v)
    }

    pub fn check_for_loop_node(&mut self, n: NodeId) -> Val {
        self.check_for(n);
        self.void_val()
    }

    pub fn check_return_node(&mut self, n: NodeId) -> Val {
        self.check_return(n);
        self.void_val()
    }

    pub fn check_break_node(&mut self, n: NodeId) -> Val {
        self.check_break(n);
        self.void_val()
    }

    pub fn check_continue_node(&mut self, n: NodeId) -> Val {
        self.check_continue(n);
        self.void_val()
    }

    pub fn check_defer_node(&mut self, n: NodeId) -> Val {
        self.check_defer(n);
        self.void_val()
    }

    pub fn check_var_decl_node(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_assign_node(&mut self, n: NodeId) -> Val {
        self.error(n, "an assignment is a statement, not a value");
    }

    pub fn check_inc_dec_node(&mut self, n: NodeId) -> Val {
        self.error(n, "an increment is a statement, not a value");
    }

    pub fn check_fn_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_struct_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_enum_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_alias_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_effect_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_handler_decl(&mut self, n: NodeId) -> Val {
        self.error(n, "a declaration is a statement, not a value");
    }

    pub fn check_inline_block(&mut self, n: NodeId) -> Val {
        self.error(n, "internal: optimizer node reached the typechecker");
    }

    pub fn check_proof_by(&mut self, n: NodeId) -> Val {
        self.error(n, "a proof statement is not a value");
    }

    pub fn check_assert_stmt(&mut self, n: NodeId) -> Val {
        self.error(n, "an assert is a statement, not a value");
    }

    pub fn check_contract_stmt(&mut self, n: NodeId) -> Val {
        self.error(n, "a contract is a statement, not a value");
    }

    pub fn check_calc_stmt(&mut self, n: NodeId) -> Val {
        self.error(n, "a calculation block is a statement, not a value");
    }

    pub fn check_reveal_stmt(&mut self, n: NodeId) -> Val {
        self.error(n, "a reveal statement is not a value");
    }

    pub fn check_with_expr(&mut self, n: NodeId) -> Val {
        self.error(n, "with is a statement, not a value");
    }
}
