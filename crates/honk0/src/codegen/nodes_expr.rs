use super::match_range::match_range;
use super::state::*;
use crate::ast::*;
use crate::diag::Line;
use crate::token::{IntStorage, TType};

fn eq_str(op: TType, eq: &'static str, ne: &'static str) -> &'static str {
    if op == TType::Eq || op == TType::DotEq {
        eq
    } else {
        ne
    }
}

fn cmp_str(op: TType) -> &'static str {
    match op {
        TType::Lt => "<",
        TType::Gt => ">",
        TType::LtEq => "<=",
        TType::GtEq => ">=",
        TType::Eq => "==",
        TType::Neq => "!=",
        _ => "",
    }
}

fn sfx_hdr(s: String, cond: bool) -> String {
    if cond { format!("{s}.hdr") } else { s }
}

fn is_en(ast: &Ast, t: TypeId) -> bool {
    matches!(ast.types[t].kind, TypeKind::Enum { .. })
}

fn is_narrower(ast: &Ast, e: Option<TypeId>, vt: Option<TypeId>) -> bool {
    matches!((e, vt), (Some(e), Some(vt)) if match (&ast.types[e].kind, &ast.types[vt].kind) {
        (TypeKind::PrimInt(a), TypeKind::PrimInt(b)) => *a != IntStorage::Varint && a != b,
        (TypeKind::PrimFloat { is_f32: a }, TypeKind::PrimFloat { is_f32: b }) => a != b,
        _ => false,
    })
}

impl<'a> CodeGen<'a> {
    fn in_scope<F: FnOnce(&mut Self)>(&mut self, f: F) {
        self.ind += 1;
        self.push_sc(SC_PLAIN);
        f(self);
        self.pop_sc();
        self.ind -= 1;
    }

    fn side_addr(&mut self, n: NodeId, ln: Line) -> String {
        if self.is_null(n) {
            return "NULL".into();
        }
        let mut t = self.ast.nodes[n].expr_type.unwrap();
        let vd = self.ast.nodes[n].vdef.filter(|&v| {
            matches!(self.ast.nodes[n].kind, NodeKind::Ident { .. })
                && self.ast.vardefs[v].ty.is_some_and(|vt| self.is_ref_t(vt))
        });
        let x = match vd {
            Some(v) => {
                t = self.ast.vardefs[v].ty.unwrap();
                let lv = self.var_loc(v);
                match self.ref_len_stg(t) >= 0 {
                    true => self.load_loc(lv, t, ln),
                    false => lv.s,
                }
            }
            None => self.gen_x(n),
        };
        sfx_hdr(x, self.is_resz_ref(t))
    }

    fn null_or_resz(
        &mut self,
        op: TType,
        lhs: NodeId,
        rhs: NodeId,
        lt: TypeId,
        ln: Line,
    ) -> Option<String> {
        let (lnull, rnull) = (self.is_null(lhs), self.is_null(rhs));
        if lnull || rnull {
            if lnull && rnull {
                return Some(eq_str(op, "1", "0").into());
            }
            let o = if lnull { rhs } else { lhs };
            let mut ot = self.ast.nodes[o].expr_type;
            let opt_vd = self.ast.nodes[o]
                .vdef
                .filter(|&v| self.ast.vardefs[v].ty.is_some_and(|t| self.is_optional(t)));
            let x = match opt_vd {
                Some(v) => {
                    let (lv, vty) = (self.var_loc(v), self.ast.vardefs[v].ty.unwrap());
                    ot = Some(vty);
                    if self.ref_len_stg(vty) >= 0 {
                        let c = if op == TType::Eq { "== 0)" } else { "!= 0)" };
                        return Some(format!("({} {c}", self.rel_parts(&lv).1));
                    }
                    lv.s
                }
                None => self.gen_x(o),
            };
            let addr = sfx_hdr(x, ot.is_some_and(|t| self.is_resz_ref(t)));
            let c = if op == TType::Eq {
                "== NULL)"
            } else {
                "!= NULL)"
            };
            return Some(format!("({addr} {c}"));
        }
        if !self.is_resz(lt) {
            return None;
        }
        Some(self.rz_eq(op, lhs, rhs, lt, ln))
    }

    fn cg_binary_x(&mut self, n: NodeId) -> String {
        let (op, lhs, rhs) = match self.ast.nodes[n].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => unreachable!(),
        };
        let ln = self.ast.nodes[n].line;
        if op == TType::DotEq || op == TType::DotNeq {
            let (lx, l) = (self.side_addr(lhs, ln), self.t());
            self.l(format!("void *{l} = (void *)({lx});"));
            let rx = self.side_addr(rhs, ln);
            let c = eq_str(op, "==", "!=");
            return format!("(uint8_t)((void *)({l}) {c} (void *)({rx}))");
        }
        if op == TType::AndAnd || op == TType::OrOr {
            let (l, t) = (self.gen_truth(lhs), self.t());
            self.l(format!("uint8_t {t} = (uint8_t)({l} != 0);"));
            if self.speculative_form(n) {
                let o = if op == TType::AndAnd { " & " } else { " | " };
                return format!("(uint8_t)({t}{o}(uint8_t)({} != 0))", self.gen_truth(rhs));
            }
            let cond = if op == TType::AndAnd {
                t.clone()
            } else {
                format!("!{t}")
            };
            let cond = self.coverage_short_circuit(ln, cond);
            self.l(format!("if ({cond}) {{"));
            self.in_scope(|cg| {
                let gt = cg.gen_truth(rhs);
                cg.l(format!("{t} = (uint8_t)({gt} != 0);"));
            });
            self.l("}");
            return t;
        }
        let lt = self.operand_t(self.ast.nodes[lhs].expr_type.unwrap());
        if let Some(res) = self.null_or_resz(op, lhs, rhs, lt, ln) {
            return res;
        }
        let (l, r) = (
            self.gen_operand_val(lhs, self.has_stmts(rhs)),
            self.gen_val(rhs),
        );
        if self.is_aggr_t(self.ast.nodes[n].expr_type) {
            return self.gen_elemwise(n, &l, &r);
        }
        let isint =
            matches!(self.ast.types[lt].kind, TypeKind::PrimInt(s) if s != IntStorage::Varint);
        let isflt = self.is_flt_t(lt);
        let is_zero = |n: NodeId| matches!(self.ast.nodes[n].kind, NodeKind::IntLit { val: 0, .. });
        let (lzero, rzero) = (is_zero(lhs), is_zero(rhs));
        let (lc, rc) = if isint || isflt || matches!(self.ast.types[lt].kind, TypeKind::PrimBool) {
            let ct = self.ct(lt, true);
            (format!("({ct})({l})"), format!("({ct})({r})"))
        } else {
            (l, r)
        };
        let cmp = cmp_str(op);
        if isint && is_unsigned(self.int_stg(lt)) {
            // Always false or true, and spelled so, as a C compiler warns of
            // such a comparison.
            let fixed = match op {
                TType::Lt if rzero => Some((&lc, 0)),
                TType::GtEq if rzero => Some((&lc, 1)),
                TType::Gt if lzero => Some((&rc, 0)),
                TType::LtEq if lzero => Some((&rc, 1)),
                _ => None,
            };
            if let Some((x, v)) = fixed {
                return format!("((void)({x}), (uint8_t){v})");
            }
        }
        if !cmp.is_empty() && (isint || isflt) {
            return format!("(uint8_t)(({lc}) {cmp} ({rc}))");
        }
        if (op == TType::Eq || op == TType::Neq) && !isint && !isflt {
            let eq = self.gen_equality(lt, &lc, &rc);
            return format!("(uint8_t)({}{eq})", eq_str(op, "", "!"));
        }
        let nonneg = self.ast.nodes[n].nonneg || self.ast.nodes[n].nobc;
        let mut x = self.arith_x(op, lt, (&lc, &rc), ln, nonneg, ("", ""));
        if let Some(dv) = self.as_division(n) {
            let x_cl = x.clone();
            x = self.fixed_div_x(&dv, &lc, |_| x_cl, ln);
        }
        x
    }

    pub fn cg_x(&mut self, n: NodeId) -> String {
        let (et, ln) = (self.ast.nodes[n].expr_type, self.ast.nodes[n].line);
        match self.ast.nodes[n].kind.clone() {
            NodeKind::IntLit { val: v, is_uns, .. } => match (v < 0 || is_uns) && self.is_u64(et) {
                true => format!("{}ULL", v as u64),
                false => Self::int_str(v),
            },
            NodeKind::FltLit { val: v, ref attr } => {
                let f32_mode = self.is_f32_t(et);
                Self::flt_str(if f32_mode { flt_at_f32(v, attr) } else { v }, f32_mode)
            }
            NodeKind::BoolLit(v) => (if v { "1" } else { "0" }).into(),
            NodeKind::NullLit if et.is_some_and(|t| self.is_resz_ref(t)) => {
                let tv = self.t();
                self.l(format!("gs_rref {tv} = {{ 0, 0 }};"));
                tv
            }
            NodeKind::NullLit => "NULL".into(),
            NodeKind::StrLit { val: ref v, .. } => {
                let (t, mut tv) = (et.unwrap(), self.t());
                if matches!(self.ast.types[t].kind, TypeKind::Slice { .. }) {
                    let (ct, raw) = (self.ct(t, true), self.str_raw(v));
                    self.l(format!("{ct} {tv} = {{ {raw}, {} }};", v.len()));
                    return tv;
                }
                let (lim, len, raw) = (self.is_lim_t(t), v.len(), self.str_raw(v));
                self.fixed_local(t, &mut tv, if lim { "{0}" } else { "" }, false);
                if lim {
                    self.l(format!("{tv}.len = {len};"));
                }
                if len > 0 {
                    self.l(format!("GS_MEMCPY({tv}.e, {raw}, {len});"));
                }
                tv
            }
            NodeKind::Ident { .. } => {
                let vd = self.ast.nodes[n].vdef.expect("Ident missing vdef");
                let vloc = self.var_loc(vd);
                let x = self.load_loc(vloc, et.unwrap(), ln);
                let v = &self.ast.vardefs[vd];
                if (v.r#unsized || v.const_lit) && is_narrower(self.ast, et, v.ty) {
                    return format!("(({}){x})", self.ct(et.unwrap(), true));
                }
                x
            }
            NodeKind::Unary { op, expr } => {
                if op == TType::BitAnd {
                    return match et.is_some_and(|t| self.is_ref_t(t)) {
                        true => self.gen_ref_val(expr, ln),
                        false => {
                            let eloc = self.gen_loc(expr);
                            self.load_loc(eloc, et.unwrap(), ln)
                        }
                    };
                }
                if op == TType::Minus && self.is_aggr_t(et) {
                    let (t, x, mut tv) = (et.unwrap(), self.gen_val(expr), self.t());
                    self.fixed_local(t, &mut tv, "", false);
                    self.gen_elemwise_neg_into(t, ln, &x, &tv);
                    return tv;
                }
                let (x, cet) = (self.gen_x(expr), self.ast.nodes[expr].expr_type.unwrap());
                let (s, ovf) = (self.int_stg(cet), self.ovf_loc_args(self.int_stg(cet), ln));
                let ct_op = Self::int_ct(self.int_stg(self.operand_t(cet)), false);
                match op {
                    TType::Minus if self.is_flt_t(cet) => format!("(-{x})"),
                    TType::Minus if self.ast.nodes[n].nobc => {
                        format!("({ct_op})(0u - (uint64_t)({x}))")
                    }
                    TType::Minus => format!("gs_neg_{}({x}{ovf})", Self::int_sfx(s)),
                    TType::Not if self.is_resz_ref(cet) => format!("({x}.hdr == 0)"),
                    TType::Not => format!("(uint8_t)(!{x})"),
                    TType::BitNot => format!("({ct_op})(~({x}))"),
                    _ => x,
                }
            }
            NodeKind::Binary { .. } => self.cg_binary_x(n),
            NodeKind::Dot { obj, ref name, .. } => {
                if let Some(vc) = self.ast.nodes[n].variant {
                    let (ei, et_id) = (self.ast.nodes[n].einst.unwrap(), et.unwrap());
                    let varmode = match self.ast.types[et_id].kind {
                        TypeKind::Enum { varmode, .. } => varmode,
                        _ => unreachable!(),
                    };
                    if varmode {
                        self.fail(ln, "variant constant in a non-fixed context reached GenX");
                    }
                    let (mut tv, tc) = (self.t(), self.tag_const(ei, vc));
                    self.fixed_local(et_id, &mut tv, "", false);
                    self.l(format!("{tv}.tag = {tc};"));
                    return tv;
                }
                if self.ast.nodes[n].field_idx < 0 && (name == "len" || name == "cap") {
                    let mut lv = self.gen_loc(obj);
                    self.deref_if_ref(&mut lv);
                    return match name == "cap" && self.is_lim_t(lv.t.unwrap()) {
                        true => self.limited_cap(&lv),
                        false => format!("({})", self.array_view(&lv).len),
                    };
                }
                let nloc = self.gen_loc(n);
                self.load_loc(nloc, et.unwrap(), ln)
            }
            NodeKind::Index { .. } => {
                let nloc = self.gen_loc_now(n);
                self.load_loc(nloc, et.unwrap(), ln)
            }
            NodeKind::SliceExpr { .. } => {
                let (s, et_id) = (self.gen_slice(n, ""), et.unwrap());
                if !self.is_static_limited(et_id) {
                    return s;
                }
                let sub = self.ast.types[et_id].array_sub().expect("a limited array");
                let slv = Loc {
                    val: true,
                    s,
                    t: Some(self.ast.slice_of(sub, ln)),
                    ..Default::default()
                };
                self.adapt_to_fixed(slv, et_id, ln)
            }
            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => {
                let to_type = self.ast.nodes[n].to_type.unwrap_or(ty);
                let nobc = self.ast.types[to_type].ix.is_some() && !self.ast.nodes[n].nobc;
                let x = if nobc {
                    let px = self.gen_pure(expr);
                    self.index_type_check(&px, to_type, ln)
                } else {
                    self.gen_x(expr)
                };
                let st = self.ast.nodes[expr].expr_type.unwrap();
                let unchk =
                    unchecked || (self.ast.types[to_type].ix.is_none() && self.ast.nodes[n].nobc);
                if let TypeKind::PrimInt(is) = self.ast.types[to_type].kind {
                    return self.cast_int(&x, st, to_type, is, unchk, ln);
                }
                let flt = if self.is_f32_t(Some(to_type)) {
                    "float"
                } else {
                    "double"
                };
                format!("({flt})({x})")
            }
            NodeKind::Call { .. } => match self.adt_from(n) {
                Some(_) => self.ctl_val_x(n),
                None => {
                    let rets = self.emit_call(n, Dst::discard(), None);
                    self.call_val0(n, &rets[0], None)
                }
            },
            NodeKind::StructLit { .. } => {
                let (mut tv, et_id) = (self.t(), et.unwrap());
                self.fixed_local(
                    et_id,
                    &mut tv,
                    if self.has_uninit_slots(et_id) {
                        "{0}"
                    } else {
                        ""
                    },
                    false,
                );
                self.struct_lit_at(n, &tv, false);
                tv
            }
            NodeKind::ArrayLit { .. } => self.gen_fixed_array_lit(n),
            NodeKind::Block { .. }
            | NodeKind::IfExpr { .. }
            | NodeKind::MatchExpr { .. }
            | NodeKind::EarlyBlock(_)
            | NodeKind::InlineBlock { .. }
            | NodeKind::LoopExpr { .. } => self.ctl_val_x(n),
            NodeKind::While { .. } | NodeKind::ForLoop { .. } => {
                self.fail(ln, "internal: loop as value")
            }
            k => self.fail(ln, format!("internal: {k:?} as value")),
        }
    }

    fn cg_if_any(&mut self, n: NodeId, d: &Dst) {
        let (cond, then_b, else_b) = match self.ast.nodes[n].kind {
            NodeKind::IfExpr {
                cond,
                then_b,
                else_b,
            } => (cond, then_b, else_b),
            _ => unreachable!(),
        };
        let flat = self.ast.nodes[n].flat;
        let (ta, ea) = if !flat && let Some(eb) = else_b {
            let t = self.leading_check(Some(then_b));
            (t, t.and_then(|_| self.leading_check(Some(eb))))
        } else {
            (None, None)
        };
        let hoist = ea.is_some() && self.same_check(ta, ea);
        let mut lbl = String::new();
        if !hoist && self.branch_chain(cond) {
            lbl = self.lbl();
            self.gen_branch(cond, flat, lbl.clone(), -1);
        }
        let mut c = if lbl.is_empty() {
            self.gen_truth(cond)
        } else {
            String::new()
        };
        let emit_b = |cg: &mut Self, b: NodeId| match cg.ast.nodes[b].kind {
            NodeKind::Block { .. } => cg.gen_block_inner(b, d.clone(), 0, -1),
            _ => cg.gen_any(b, d.clone()),
        };
        if flat {
            let h = if lbl.is_empty() {
                format!("if (!({c})) {{")
            } else {
                "{".into()
            };
            self.l(h);
            self.in_scope(|cg| {
                emit_b(cg, else_b.unwrap());
                if let Some(sc) = cg.cscopes.last_mut() {
                    sc.saves.clear();
                }
            });
            self.l("}");
            if !lbl.is_empty() {
                self.l(format!("{lbl}:;"));
            }
            self.push_sc(SC_PLAIN);
            self.gen_block_inner(then_b, d.clone(), 0, -1);
            self.pop_sc();
            self.termjump = false;
            return;
        }
        if hoist {
            let (ta_n, ea_n) = (ta.unwrap(), ea.unwrap());
            let ct = self.t();
            self.l(format!("uint8_t {ct} = (uint8_t)({c});"));
            self.emit_hoisted_check(ta_n, ea_n, &ct);
            c = ct;
            self.ast.nodes[ta_n].nobc = true;
            self.ast.nodes[ea_n].nobc = true;
        }
        let h = if lbl.is_empty() {
            format!("if ({c}) {{")
        } else {
            "{".into()
        };
        self.l(h);
        self.in_scope(|cg| cg.gen_block_inner(then_b, d.clone(), 0, -1));
        if let Some(eb) = else_b {
            let el = (!lbl.is_empty()).then(|| self.lbl());
            match &el {
                None => self.l("} else {"),
                Some(el) => self.l(format!("}}\ngoto {el};\n{lbl}:;\n{{")),
            }
            self.in_scope(|cg| emit_b(cg, eb));
            self.l("}");
            if let Some(el) = el {
                self.l(format!("{el}:;"));
            }
        } else {
            self.l("}");
            if !lbl.is_empty() {
                self.l(format!("{lbl}:;"));
            }
        }
        self.termjump = false;
        if hoist {
            self.ast.nodes[ta.unwrap()].nobc = false;
            self.ast.nodes[ea.unwrap()].nobc = false;
        }
    }

    fn match_tag(
        &mut self,
        scr: NodeId,
        et: TypeId,
        en: EnumId,
        isref: bool,
    ) -> (String, String, String) {
        let vm = matches!(
            self.ast.types[et].kind,
            TypeKind::Enum { varmode: true, .. }
        );
        if !vm && !isref {
            let s = self.gen_x(scr);
            let snap = if Self::is_cname(&s) {
                s
            } else {
                self.snapshot(et, &s)
            };
            return (String::new(), snap.clone(), format!("{snap}.tag"));
        }
        let mut rz_len = String::new();
        let ptr = if self.is_resz(et) {
            let mut lv = self.gen_loc(scr);
            self.deref_if_ref(&mut lv);
            if !lv.hdr.is_empty() {
                rz_len = self.rz_len_lv(et, &lv.hdr);
            }
            lv.s
        } else if isref {
            let x = self.gen_pure(scr);
            if vm { x } else { format!("((uint8_t *){x})") }
        } else {
            self.gen_ptr(scr, None)
        };
        let tg = if vm {
            format!("*({} *){ptr}", Self::int_ct(self.tag_store(en), false))
        } else {
            format!("(({} *){ptr})->tag", self.ct(et, true))
        };
        // A resizable scrutinee's tail length, which its payload's binder
        // takes (language §3.5).
        (ptr, rz_len, tg)
    }

    fn bind_match_arm(
        &mut self,
        arm: &MatchArm,
        et: TypeId,
        en: EnumId,
        sv: &str,
        p: &str,
        isref: bool,
    ) {
        let (binder, v) = (arm.binder.unwrap(), arm.variants[0]);
        let (vt, mut bn) = (self.variant_type(et, v), self.local_name(binder));
        let v_nm = Self::sanitize(&self.ast.enums[en].variants[v].name);
        let (vm, ts) = (
            matches!(
                self.ast.types[et].kind,
                TypeKind::Enum { varmode: true, .. }
            ),
            self.tag_size(en),
        );
        let payload = match (vm, isref) {
            (true, _) => format!("({p} + {ts})"),
            (false, true) => {
                let ct = self.ct(et, true);
                format!("((uint8_t *)&(({ct} *){p})->u.v_{v_nm})")
            }
            _ => String::new(),
        };
        if vm && self.is_resz(vt) && !sv.is_empty() && !arm.pat.as_ref().is_some_and(|pt| pt.by_ref)
        {
            // A resizable payload binds by value as a header over the
            // payload in place: its layout is a resizable struct's.
            self.l(format!(
                "gs_rhdr {bn};\n{bn}.base = {payload};\n{bn}.len = {sv};"
            ));
        } else if arm.pat.as_ref().is_some_and(|pt| pt.by_ref) {
            let ty = if self.is_bytes_t(vt) {
                "uint8_t".into()
            } else {
                self.ct(vt, true)
            };
            self.l(format!("{ty} *{bn} = ({ty} *)({payload});"));
        } else if self.is_bytes_t(vt) {
            let stk = self.alloc_stk(true);
            let top = self.top(&stk);
            let sz = self.t();
            let szx = self.size_x(vt, &payload);
            self.l(format!("uint8_t *{bn} = {top};\nint64_t {sz} = {szx};"));
            self.l(format!("GS_MEMCPY({top}, {payload}, (size_t){sz});"));
            self.save_base(true, &stk, &bn);
            self.vstk.insert(binder, stk.clone());
            self.bump(&stk, &sz);
        } else if Self::empty_layout(&self.ast.enums[en].variants[v].fields) {
            self.fixed_local(vt, &mut bn, "{0}", false);
        } else {
            let init = if payload.is_empty() {
                format!("{sv}.u.v_{v_nm}")
            } else {
                format!("*({} *)({payload})", self.ct(vt, true))
            };
            self.fixed_local(vt, &mut bn, &init, true);
        }
        self.vnames.insert(binder, bn);
    }

    fn cg_match_any(&mut self, n: NodeId, d: &Dst) {
        let (scrutinee, arms) = match self.ast.nodes[n].kind.clone() {
            NodeKind::MatchExpr { scrutinee, arms } => (scrutinee, arms),
            _ => unreachable!(),
        };
        let st = self.ast.nodes[scrutinee].expr_type.unwrap();
        let et_opt = match self.ast.types[st].kind {
            TypeKind::Ref { sub, .. } if is_en(self.ast, sub) => Some((sub, true)),
            TypeKind::Enum { .. } => Some((st, false)),
            _ => None,
        };
        let Some((et, isref)) = et_opt else {
            let (x, sct) = (self.gen_pure(scrutinee), self.ct(st, true));
            let xs = format!("({sct})({x})");
            for (i, arm) in arms.iter().enumerate() {
                let pfx = if i == 0 { "" } else { "} else " };
                let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
                if is_wild {
                    self.l(if i == 0 { "{" } else { "} else {" });
                } else {
                    let min = int_range(self.int_storage_of(st)).0;
                    let conds: Vec<_> = arm
                        .ranges
                        .iter()
                        .map(|r| match_range(&xs, &sct, r, min))
                        .collect();
                    self.l(format!("{pfx}if ({}) {{", conds.join(" || ")));
                }
                self.in_scope(|cg| {
                    if let Some(pattern) = &arm.pat {
                        cg.coverage_hit(pattern.at, "match_arm");
                    }
                    if let Some(b) = arm.body {
                        cg.gen_any(b, d.clone());
                    }
                });
            }
            if !arms.is_empty() {
                self.l("}");
            }
            self.termjump = false;
            return;
        };
        let en = match self.ast.types[et].kind {
            TypeKind::Enum { en, .. } => en,
            _ => unreachable!(),
        };
        let ei = self.ei_of(et);
        let (p, sv, tag) = self.match_tag(scrutinee, et, en, isref);
        self.l(format!("switch ({tag}) {{"));
        let mut haswild = false;
        for arm in &arms {
            let is_wild = arm.pat.as_ref().is_some_and(|p| p.is_wildcard);
            haswild |= is_wild;
            let mut cases = String::new();
            if is_wild {
                cases = "default: ".into();
            } else {
                for &v in &arm.variants {
                    cases += &format!("case {}: ", self.tag_const(ei, v));
                }
            }
            self.l(format!("{cases}{{"));
            self.in_scope(|cg| {
                if let Some(pattern) = &arm.pat {
                    cg.coverage_hit(pattern.at, "match_arm");
                }
                if arm.binder.is_some() {
                    cg.bind_match_arm(arm, et, en, &sv, &p, isref);
                }
                if let Some(b) = arm.body {
                    cg.gen_any(b, d.clone());
                }
            });
            self.l("} break;");
        }
        if !haswild {
            let loc = self.loc_args(self.ast.nodes[n].line);
            self.l(format!("default: GS_UNREACHABLE({loc});"));
        }
        self.l("}");
        self.termjump = false;
    }

    pub fn cg_any(&mut self, n: NodeId, d: Dst) {
        let (et, ln) = (self.ast.nodes[n].expr_type, self.ast.nodes[n].line);
        match self.ast.nodes[n].kind {
            NodeKind::Block { .. } => {
                let f = self.gen_inline_args(n);
                self.in_scope(|cg| cg.gen_block_inner(n, d, f, -1));
            }
            NodeKind::IfExpr { .. } => self.cg_if_any(n, &d),
            NodeKind::MatchExpr { .. } => self.cg_match_any(n, &d),
            NodeKind::Call { .. } => self.cg_call_any(n, &d),
            NodeKind::EarlyBlock(_) => self.cg_early_block_any(n, &d),
            NodeKind::InlineBlock { .. } => self.cg_inline_block_any(n, &d),
            NodeKind::While { .. } => self.cg_while_any(n, &d),
            NodeKind::LoopExpr { .. } => self.cg_loop_expr_any(n, &d),
            NodeKind::ForLoop { .. } => self.cg_for_loop_any(n, &d),
            NodeKind::Unary {
                op: TType::Minus,
                expr: child,
            } if d.k == DstKind::LValue && self.is_aggr_t(et) => {
                let v = self.gen_val(child);
                self.gen_elemwise_neg_into(et.unwrap(), ln, &v, &d.s);
            }
            NodeKind::Binary { op, lhs, rhs } if d.k == DstKind::LValue && self.is_aggr_t(et) => {
                let (l, r) = self.elemwise_operands(n);
                let et_u = et.unwrap();
                let lt = self.operand_t(self.ast.nodes[lhs].expr_type.unwrap());
                let rt = self.operand_t(self.ast.nodes[rhs].expr_type.unwrap());
                let ek = std::mem::discriminant(&self.ast.types[et_u].kind);
                let ld = std::mem::discriminant(&self.ast.types[lt].kind) != ek;
                let rd = std::mem::discriminant(&self.ast.types[rt].kind) != ek;
                self.gen_elemwise_into(et_u, op, ln, (&l, &r), &d.s, (ld, rd));
            }
            NodeKind::SliceExpr { .. }
                if d.k == DstKind::LValue
                    && d.t.is_some_and(|dt| {
                        matches!(self.ast.types[dt].kind, TypeKind::Slice { .. })
                    })
                    && et.is_some_and(|e| {
                        matches!(self.ast.types[e].kind, TypeKind::Slice { .. })
                    }) =>
            {
                if self.ct(d.t.unwrap(), true) == self.ct(et.unwrap(), true) && Self::is_cname(&d.s)
                {
                    self.gen_slice(n, &d.s);
                } else {
                    self.leaf_any(n, &d);
                }
            }
            NodeKind::Return { .. }
            | NodeKind::Break(_)
            | NodeKind::Continue
            | NodeKind::Defer(_)
            | NodeKind::VarDecl { .. }
            | NodeKind::Assign { .. }
            | NodeKind::IncDec { .. }
            | NodeKind::FnDecl(_)
            | NodeKind::AssertStmt { .. } => self.gen_stmt2(n),
            _ => self.leaf_any(n, &d),
        }
    }
}
