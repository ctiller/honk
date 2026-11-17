use crate::ast::*;
use crate::codegen::CodeGen;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage, TType};

const RESZ_ERR: &str = "a reference to a resizable value nested in a variable-size prefix or an ADT payload is unsupported; reference the owning variable";

fn is_nonneg_int(k: &NodeKind) -> bool {
    matches!(k, NodeKind::IntLit { val, is_uns: false, .. } if *val >= 0)
}

fn check_free_path(ast: &Ast, n: NodeId) -> bool {
    match ast.nodes[n].kind {
        NodeKind::Ident { .. } => ast.nodes[n].vdef.is_some(),
        NodeKind::Dot { obj, .. } if ast.nodes[n].is_field() => check_free_path(ast, obj),
        _ => false,
    }
}

fn bin_parts(ast: &Ast, n: NodeId) -> Option<(TType, NodeId, NodeId)> {
    match ast.nodes[n].kind {
        NodeKind::Binary { op, lhs, rhs } => Some((op, lhs, rhs)),
        _ => None,
    }
}

fn un_parts(ast: &Ast, n: NodeId) -> Option<(TType, NodeId)> {
    match ast.nodes[n].kind {
        NodeKind::Unary { op, expr } => Some((op, expr)),
        _ => None,
    }
}

fn is_rel_op(o: TType) -> bool {
    use TType::*;
    matches!(o, Eq | Neq | Lt | Gt | LtEq | GtEq)
}

fn is_sc_k(k: &TypeKind) -> bool {
    matches!(
        k,
        TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } | TypeKind::PrimBool
    )
}

fn is_scalar(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| is_sc_k(&ast.types[t].kind))
}

fn is_flt(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::PrimFloat { .. }))
}

fn is_int(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| ast.types[t].is_int_t())
}

fn int_wraps(ast: &Ast, ty: Option<TypeId>) -> bool {
    ty.is_some_and(|t| matches!(ast.types[t].kind, TypeKind::PrimInt(s) if crate::ast::types::int_range(s).0 == 0))
}

fn cast_exact(ast: &Ast, st: TypeId, to: TypeId) -> bool {
    let (TypeKind::PrimInt(s), TypeKind::PrimInt(d)) = (&ast.types[st].kind, &ast.types[to].kind)
    else {
        return false;
    };
    if *s == IntStorage::U64 {
        return *d == IntStorage::U64;
    }
    let (r1, r2) = (
        crate::ast::types::int_range(*s),
        crate::ast::types::int_range(*d),
    );
    r1.0 >= r2.0 && r1.1 <= r2.1
}

fn not_fat_ref(ast: &Ast, ty: Option<TypeId>) -> bool {
    let Some(t) = ty else { return false };
    !matches!(ast.types[t].kind, TypeKind::Ref { .. }) || ast.types[t].is_plain_ref()
}

fn deref_all(cg: &mut CodeGen, lv: &mut Loc) {
    while matches!(cg.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
        cg.deref_loc(lv);
    }
}

fn block_tail(ast: &Ast, n: NodeId) -> Option<(&[NodeId], NodeId)> {
    let b = match ast.nodes[n].kind {
        NodeKind::InlineBlock { body, .. } => body,
        NodeKind::Block { .. } => n,
        _ => return None,
    };
    match ast.nodes[b].kind {
        NodeKind::Block {
            ref stmts,
            tail: Some(t),
            ..
        } => Some((stmts, t)),
        _ => None,
    }
}

fn scalar_var_init(ast: &Ast, st: NodeId) -> Option<NodeId> {
    let nst = &ast.nodes[st];
    if nst.defs.len() == 1
        && let NodeKind::VarDecl {
            is_global: false,
            by_ref: false,
            ref inits,
            ..
        } = nst.kind
        && inits.len() == 1
        && is_scalar(ast, ast.vardefs[nst.defs[0]].ty)
    {
        return Some(inits[0]);
    }
    None
}

impl<'a> CodeGen<'a> {
    fn emit_cond_jump(&mut self, cond: &str, lbl: &str, esc: i32) {
        let r = esc >= 0
            && (esc as usize..self.cscopes.len()).any(|i| !self.cscopes[i].saves.is_empty());
        let if_c = if cond.is_empty() {
            String::new()
        } else {
            format!("if ({cond}) ")
        };
        if !r {
            self.l(format!("{if_c}goto {lbl};"));
        } else {
            if !cond.is_empty() {
                self.l(format!("if ({cond}) {{"));
                self.ind += 1;
            }
            self.emit_exit_restores(esc);
            self.l(format!("goto {lbl};"));
            if !cond.is_empty() {
                self.ind -= 1;
                self.l("}");
            }
        }
    }

    pub fn adapt_to_fixed(&mut self, lv: Loc, et: TypeId, ln: Line) -> String {
        let lvt = lv.t.expect("lv t missing");
        if matches!(self.ast.types[et].kind, TypeKind::Enum { .. })
            && matches!(self.ast.types[lvt].kind, TypeKind::Variant { .. })
        {
            assert!(lv.val);
            let vi = match self.ast.types[lvt].kind {
                TypeKind::Variant { variant, .. } => variant.unwrap_or(0),
                _ => 0,
            };
            let (ei, mut tv) = (self.ei_of(et), self.t());
            let init = if self.has_uninit_slots(et) { "{0}" } else { "" };
            self.fixed_local(et, &mut tv, init, false);
            let (tc, en) = (self.tag_const(ei, vi), self.ast.enuminsts[ei].en);
            let vfields = self.ast.enums[en].variants[vi].fields.clone();
            let vname = Self::sanitize(&self.ast.enums[en].variants[vi].name);
            self.l(format!("{tv}.tag = {tc};"));
            if !Self::empty_layout(&vfields) {
                self.l(format!("{tv}.u.v_{vname} = {};", lv.s));
            }
            return tv;
        }
        if let TypeKind::Enum { en, .. } = self.ast.types[et].kind {
            let (ei, ts, mut tv) = (self.ei_of(et), self.tag_size(en), self.t());
            self.fixed_local(et, &mut tv, "", false);
            let tag_ct = Self::int_ct(self.tag_store(en), true);
            let lvs = &lv.s;
            self.l(format!(
                "{tv}.tag = *({tag_ct} *)({lvs});\nswitch ({tv}.tag) {{"
            ));
            let vnames: Vec<String> = self.ast.enums[en]
                .variants
                .iter()
                .map(|var| Self::sanitize(&var.name))
                .collect();
            for (vi, vn) in vnames.into_iter().enumerate() {
                let (psz, tc) = (self.variant_layout(ei, vi).size, self.tag_const(ei, vi));
                let cp = if psz > 0 {
                    format!("GS_MEMCPY(&{tv}.u.v_{vn}, {lvs} + {ts}, {psz}); ")
                } else {
                    String::new()
                };
                self.l(format!("case {tc}: {cp}break;"));
            }
            self.l("}");
            return tv;
        }
        assert!(self.ast.types[et].is_array_kind(ArrayKind::Limited));
        let mut tv = self.t();
        self.fixed_local(et, &mut tv, "", false);
        self.copy_into_limited(lv, et, ln, &tv, false);
        tv
    }

    pub fn copy_into_limited(&mut self, lv: Loc, et: TypeId, ln: Line, dst: &str, overlap: bool) {
        let (v, nn) = (self.array_view(&lv), self.t());
        let (asz, la) = (self.arr_size(et), self.loc_args(ln));
        let cp = if overlap {
            "gs_memmove"
        } else {
            Self::copy_fn()
        };
        let fsz = self.fixed_size(self.ast.types[et].sub().unwrap());
        let lct = Self::int_ct(self.len_store(et), true);
        let (vl, ve) = (v.len, v.elems);
        self.l(format!("int64_t {nn} = {vl};\nif ({nn} > {asz}) gs_checkfail(3, {nn}, {asz}, 0, GS_E_CAPACITY, {la});\n{cp}({dst}.e, {ve}, (size_t)({nn} * {fsz}));\n{dst}.len = ({lct}){nn};"));
    }

    pub fn adapts_to_limited(&self, n: NodeId, want: TypeId) -> bool {
        let nt = self.ast.nodes[n].expr_type.expect("typed node");
        if !self.is_static_limited(want) || self.fillvalues.contains_key(&n) {
            return false;
        }
        let st = if self.ast.types[nt].is_plain_ref() {
            self.ast.types[nt].sub().unwrap()
        } else {
            nt
        };
        let k = &self.ast.types[st].kind;
        matches!(k, TypeKind::Array { .. } | TypeKind::Slice { .. }) && !self.t_eq(st, want)
    }

    pub fn gen_into_limited(&mut self, n: NodeId, want: TypeId, dst: &str, overlap: bool) -> bool {
        let nt = self.ast.nodes[n].expr_type.expect("typed node");
        if !self.is_static_limited(want) || self.fillvalues.contains_key(&n) {
            return false;
        }
        let is_id_idx = matches!(
            self.ast.nodes[n].kind,
            NodeKind::Ident { .. } | NodeKind::Index { .. }
        );
        let ln = self.ast.nodes[n].line;
        let mut lv = if self.adapts_to_limited(n, want) {
            self.gen_loc(n)
        } else if !self.t_eq(nt, want) {
            return false;
        } else if matches!(self.ast.nodes[n].kind, NodeKind::SliceExpr { .. }) {
            let sub = self.ast.types[want].sub().unwrap();
            Loc {
                s: self.gen_slice(n, ""),
                t: Some(self.ast.slice_of(sub, ln)),
                val: true,
                ..Loc::default()
            }
        } else if self.ast.nodes[n].is_field() || is_id_idx {
            let mut l = self.gen_loc(n);
            deref_all(self, &mut l);
            let lvt = l.t.unwrap_or(0);
            let k = &self.ast.types[lvt].kind;
            let (sl, arr) = (
                matches!(k, TypeKind::Slice { .. }),
                matches!(k, TypeKind::Array { .. }),
            );
            if !sl && (!arr || self.t_eq(lvt, want)) {
                let val = self.load_loc(l, want, ln);
                self.l(format!("{dst} = {val};"));
                return true;
            }
            l
        } else {
            return false;
        };
        deref_all(self, &mut lv);
        self.copy_into_limited(lv, want, ln, dst, overlap);
        true
    }

    pub fn bytes_addr_of(&mut self, lv: &Loc) -> String {
        if lv.val {
            format!("(uint8_t *)&{}", lv.s)
        } else {
            lv.s.clone()
        }
    }

    pub fn gen_ref_val(&mut self, child: NodeId, ln: Line) -> String {
        if let Some(vd) = self.ast.nodes[child].vdef {
            let ty = self.ast.vardefs[vd].ty.expect("vd ty missing");
            if matches!(self.ast.nodes[child].kind, NodeKind::Ident { .. }) && self.is_resz(ty) {
                let (t, h, stk) = (self.t(), self.hdr_lv(vd), self.v_stk_of(vd));
                self.l(format!("gs_rref {t} = {{ (gs_rhdr *)&{h}, {stk} }};"));
                return t;
            }
        }
        let lv = self.gen_loc(child);
        let lvt = lv.t.expect("gen_ref_val on untyped Loc");
        if let TypeKind::Ref { len_storage, .. } = self.ast.types[lvt].kind {
            return if len_storage.is_some() {
                self.load_loc(lv, lvt, ln)
            } else {
                lv.s
            };
        }
        if self.is_resz(lvt) {
            if lv.hdr.is_empty() || lv.stk.is_empty() {
                self.fail(ln, RESZ_ERR);
            }
            let t = self.t();
            let (h, stk) = (&lv.hdr, &lv.stk);
            self.l(format!("gs_rref {t} = {{ (gs_rhdr *)&{h}, {stk} }};"));
            return t;
        }
        if lv.val { format!("&{}", lv.s) } else { lv.s }
    }

    pub fn gen_xd(&mut self, n: NodeId, want: TypeId) -> String {
        if let Some(lv) = self.fillvalues.get(&n).cloned() {
            return self.load_loc(lv, want, self.ast.nodes[n].line);
        }
        if self.adapts_to_limited(n, want) {
            let mut lv = self.gen_loc(n);
            deref_all(self, &mut lv);
            return self.adapt_to_fixed(lv, want, self.ast.nodes[n].line);
        }
        if let Some(x) = self.temp_ref_arg(n, want) {
            return x;
        }
        let nt = self.ast.nodes[n].expr_type;
        if !self.needs_deref(nt, Some(want)) {
            return self.gen_x(n);
        }
        let sub = self.ast.types[nt.unwrap()].sub().unwrap();
        let sl = matches!(self.ast.types[want].kind, TypeKind::Slice { .. });
        let arr = matches!(self.ast.types[sub].kind, TypeKind::Array { .. });
        if sl && arr {
            let mut lv = self.gen_loc(n);
            deref_all(self, &mut lv);
            return self.load_loc(lv, want, self.ast.nodes[n].line);
        }
        let x = self.gen_x(n);
        if self.ast.types[sub].is_varint_t() {
            format!("gs_zig_read({x})")
        } else if self.is_resz(sub) || self.is_bytes_t(sub) {
            x
        } else {
            self.pointee_lv(&x, sub)
        }
    }

    pub fn gen_truth(&mut self, n: NodeId) -> String {
        let x = self.gen_x(n);
        let t = self.ast.nodes[n].expr_type.unwrap_or(0);
        let truth = if matches!(self.ast.types[t].kind, TypeKind::Ref { sub, .. } if self.is_resz(sub))
        {
            format!("({x}.hdr != 0)")
        } else {
            x
        };
        self.coverage_truth(self.ast.nodes[n].line, truth)
    }

    pub fn speculative_form(&self, b: NodeId) -> bool {
        let Some((_, _, r)) = bin_parts(self.ast, b) else {
            return false;
        };
        self.coverage.is_none()
            && self.in_straight_loop()
            && self.speculatable(r, self.ast.nodes[b].spec_idx > 0, true, &mut 24)
    }

    pub fn chain_op(&self, n: NodeId) -> Option<NodeId> {
        let (op, _, _) = bin_parts(self.ast, n)?;
        matches!(op, TType::AndAnd | TType::OrOr)
            .then_some(n)
            .filter(|_| !self.speculative_form(n))
    }

    pub fn branch_call(&self, n: NodeId) -> Option<NodeId> {
        let et = self.ast.nodes[n].expr_type?;
        let ib = matches!(self.ast.nodes[n].kind, NodeKind::InlineBlock { .. })
            && self.adt_from(n).is_none();
        (ib && matches!(self.ast.types[et].kind, TypeKind::PrimBool)).then_some(n)
    }

    pub fn branch_chain(&self, mut n: NodeId) -> bool {
        while let Some((TType::Not, expr)) = un_parts(self.ast, n) {
            n = expr;
        }
        self.chain_op(n).is_some() || self.branch_call(n).is_some()
    }

    pub fn range_test(&self, b: NodeId) -> Option<(NodeId, NodeId)> {
        let (op, left, right) = bin_parts(self.ast, b)?;
        let ors = op == TType::OrOr;
        let ((o1, f1), (o2, f2)) = if ors {
            ((TType::Lt, TType::Gt), (TType::GtEq, TType::LtEq))
        } else {
            ((TType::GtEq, TType::LtEq), (TType::Lt, TType::Gt))
        };
        let cmp = |n: NodeId, exp, flp| {
            let (co, cl, cr) = bin_parts(self.ast, n)?;
            if co != exp && co != flp {
                return None;
            }
            let t = self.operand_t(self.ast.nodes[cl].expr_type?);
            let TypeKind::PrimInt(s) = self.ast.types[t].kind else {
                return None;
            };
            if crate::ast::types::int_range(s).0 >= 0 || s == IntStorage::Varint {
                return None;
            }
            Some(if co == exp { (cl, cr) } else { (cr, cl) })
        };
        let (x0, z) = cmp(left, o1, f1)?;
        let (x1, y) = cmp(right, o2, f2)?;
        let z_zero = matches!(self.ast.nodes[z].kind, NodeKind::IntLit { val: 0, .. });
        if !z_zero || self.ast.nodes[x0].vdef.is_none() || !self.same_path(x0, x1) {
            return None;
        }
        let m = self.ast.nodes[y].member;
        let is_lc = m == crate::builtins::BuiltinKind::Len as i32
            || m == crate::builtins::BuiltinKind::Cap as i32;
        let ok = is_nonneg_int(&self.ast.nodes[y].kind)
            || (is_lc
                && matches!(self.ast.nodes[y].kind, NodeKind::Dot { obj, .. } if check_free_path(self.ast, obj)));
        ok.then_some((x0, y))
    }

    pub fn gen_branch(&mut self, n: NodeId, when: bool, lbl: String, exitscope: i32) {
        // Jump-chain lowering bypasses the source condition's truth value.
        // Instrumented builds evaluate that value so its outcome is counted.
        if self.coverage.is_some() {
            self.gen_value_branch(n, when, lbl, exitscope);
            return;
        }
        if let Some((TType::Not, expr)) = un_parts(self.ast, n) {
            return self.gen_branch(expr, !when, lbl, exitscope);
        }
        if let NodeKind::BoolLit(v) = self.ast.nodes[n].kind {
            if v == when {
                self.emit_cond_jump("", &lbl, exitscope);
            }
            return;
        }
        let b = self.chain_op(n);
        let range = b.and_then(|bin| self.range_test(bin));
        if let (Some(bin), None) = (b, range) {
            let (b_op, b_l, b_r) = bin_parts(self.ast, bin).unwrap();
            let same = (b_op == TType::AndAnd) == when;
            let target = if same { self.lbl() } else { lbl.clone() };
            let (w1, sc1) = if same { (!when, -1) } else { (when, exitscope) };
            self.gen_branch(b_l, w1, target.clone(), sc1);
            self.gen_branch(b_r, when, lbl, exitscope);
            if same {
                self.l(format!("{target}:;"));
            }
            return;
        }
        if let Some(ib) = self.branch_call(n) {
            self.push_sc(SC_PLAIN);
            let esc = if exitscope >= 0 {
                exitscope
            } else {
                self.cscopes.len() as i32 - 1
            };
            let d = Dst {
                k: DstKind::Branch,
                s: lbl,
                t: self.ast.nodes[ib].expr_type,
                when,
                exitscope: esc,
                ..Dst::discard()
            };
            self.cg_inline_block_any(ib, &d);
            self.pop_sc();
            return;
        }
        if let Some((rx, ry)) = range {
            let (xl, xr) = (self.gen_x(rx), self.gen_x(ry));
            let cmp = if bin_parts(self.ast, b.unwrap()).unwrap().0 == TType::OrOr {
                ">="
            } else {
                "<"
            };
            let raw = format!("(uint64_t)(int64_t)({xl}) {cmp} (uint64_t)(int64_t)({xr})");
            let c = if when { raw } else { format!("!({raw})") };
            self.emit_cond_jump(&c, &lbl, exitscope);
            return;
        }
        self.gen_value_branch(n, when, lbl, exitscope);
    }

    fn gen_value_branch(&mut self, n: NodeId, when: bool, lbl: String, exitscope: i32) {
        self.push_sc(SC_PLAIN);
        let mut x = self.gen_truth(n);
        if !self.cscopes.last().unwrap().saves.is_empty() {
            let t = self.t();
            self.l(format!("uint8_t {t} = (uint8_t)({x} != 0);"));
            x = t;
        }
        self.pop_sc();
        let c = if when { x } else { format!("!({x})") };
        self.emit_cond_jump(&c, &lbl, exitscope);
    }

    pub fn speculatable(&self, n: NodeId, idxok: bool, truth: bool, budget: &mut i32) -> bool {
        *budget -= 1;
        if *budget < 0 {
            return false;
        }
        let t = self.ast.nodes[n].expr_type;
        match self.ast.nodes[n].kind {
            NodeKind::IntLit { .. } | NodeKind::FltLit { .. } | NodeKind::BoolLit(_) => true,
            NodeKind::Ident { .. } => {
                let vt = self.ast.nodes[n]
                    .vdef
                    .and_then(|vd| self.ast.vardefs[vd].ty);
                let v_opt = vt.is_some_and(|v| self.ast.types[v].is_optional());
                let t_opt = t.is_some_and(|y| self.ast.types[y].is_optional());
                if truth && v_opt && t_opt {
                    return true;
                }
                let r_sc = vt
                    .filter(|&v| self.ast.types[v].is_plain_ref())
                    .and_then(|v| self.ast.types[v].ref_sub());
                (is_scalar(self.ast, vt) || is_scalar(self.ast, r_sc))
                    && is_scalar(self.ast, t.map(|y| self.operand_t(y)))
            }
            NodeKind::Unary { op, expr } => {
                let ok = match op {
                    TType::Not => return self.speculatable(expr, idxok, true, budget),
                    TType::BitNot => is_int(self.ast, t),
                    TType::Minus => is_flt(self.ast, t),
                    _ => false,
                };
                ok && self.speculatable(expr, idxok, false, budget)
            }
            NodeKind::Binary { op, lhs, rhs } => {
                use TType::*;
                if matches!(op, AndAnd | OrOr) {
                    return self.speculatable(lhs, idxok, true, budget)
                        && self.speculatable(rhs, idxok, true, budget);
                }
                if matches!(op, Eq | Neq) {
                    let nl = matches!(self.ast.nodes[lhs].kind, NodeKind::NullLit);
                    let nr = matches!(self.ast.nodes[rhs].kind, NodeKind::NullLit);
                    if nl || nr {
                        let o = if nl { rhs } else { lhs };
                        let ot = self.ast.nodes[o].vdef.and_then(|v| self.ast.vardefs[v].ty);
                        let opt = ot.is_some_and(|y| self.ast.types[y].is_optional());
                        return matches!(self.ast.nodes[o].kind, NodeKind::NullLit) || opt;
                    }
                }
                let lt = self.ast.nodes[lhs].expr_type.map(|y| self.operand_t(y));
                let rt = self.ast.nodes[rhs].expr_type.map(|y| self.operand_t(y));
                let is_bw = matches!(op, BitAnd | BitOr | Xor | Shl | Shr);
                let is_arith = matches!(op, Plus | Minus | Mul);
                let ok = if is_rel_op(op) {
                    is_scalar(self.ast, lt) && is_scalar(self.ast, rt)
                } else if is_bw {
                    is_int(self.ast, lt) && is_int(self.ast, t)
                } else if is_arith {
                    (int_wraps(self.ast, lt) || is_flt(self.ast, lt)) && is_scalar(self.ast, t)
                } else {
                    op == Div && is_flt(self.ast, lt) && is_scalar(self.ast, t)
                };
                ok && self.speculatable(lhs, idxok, false, budget)
                    && self.speculatable(rhs, idxok, false, budget)
            }
            NodeKind::Dot { obj, .. } => {
                let m = self.ast.nodes[n].member;
                let bk = crate::builtins::BuiltinKind::Len as i32;
                let bc = crate::builtins::BuiltinKind::Cap as i32;
                if m == bk || m == bc {
                    return self.speculatable_place(obj, idxok, budget);
                }
                if !self.ast.nodes[n].is_field()
                    || !is_scalar(self.ast, t.map(|y| self.operand_t(y)))
                {
                    return false;
                }
                let ot = self.ast.nodes[obj]
                    .expr_type
                    .map(|y| self.operand_t(y))
                    .unwrap_or(0);
                let TypeKind::Struct { st, .. } = &self.ast.types[ot].kind else {
                    return false;
                };
                let ft = self.ast.structs[*st].fields[self.ast.nodes[n].field_idx as usize].ty;
                self.is_fix(ot)
                    && is_scalar(self.ast, ft)
                    && self.speculatable_place(obj, idxok, budget)
            }
            NodeKind::Index { obj, idx } => {
                let in_r = crate::bce::index_in_range_by_type(self.ast, n)
                    || (idxok && self.ast.nodes[n].nobc);
                let sc = is_scalar(self.ast, t.map(|y| self.operand_t(y)));
                in_r && sc
                    && self.speculatable_place(obj, idxok, budget)
                    && self.speculatable(idx, idxok, false, budget)
            }
            NodeKind::AsCast {
                expr,
                ty,
                unchecked,
            } => {
                let ty = self.ast.nodes[n].to_type.unwrap_or(ty);
                let st = self.ast.nodes[expr].expr_type;
                let no_bc = self.ast.types[ty].is_index_t() && !self.ast.nodes[n].nobc;
                if !(is_int(self.ast, st) || is_flt(self.ast, st)) || no_bc {
                    return false;
                }
                let flt = matches!(self.ast.types[ty].kind, TypeKind::PrimFloat { .. });
                let sty = st.unwrap();
                let exact = self.t_eq(sty, ty) || cast_exact(self.ast, sty, ty);
                (flt || unchecked || exact) && self.speculatable(expr, idxok, false, budget)
            }
            NodeKind::InlineBlock { .. } | NodeKind::Block { .. } => {
                let Some((stmts, tail)) = block_tail(self.ast, n) else {
                    return false;
                };
                for &st in stmts {
                    let Some(init) = scalar_var_init(self.ast, st) else {
                        return false;
                    };
                    if !self.speculatable(init, idxok, false, budget) {
                        return false;
                    }
                }
                self.speculatable(tail, idxok, truth, budget)
            }
            _ => false,
        }
    }

    pub fn speculatable_place(&self, n: NodeId, idxok: bool, budget: &mut i32) -> bool {
        *budget -= 1;
        if *budget < 0 {
            return false;
        }
        let node = &self.ast.nodes[n];
        match node.kind {
            NodeKind::Ident { .. } => {
                not_fat_ref(self.ast, node.vdef.and_then(|vd| self.ast.vardefs[vd].ty))
            }
            NodeKind::Dot { obj, .. } if node.is_field() => {
                let ot = self.ast.nodes[obj]
                    .expr_type
                    .map(|et| self.operand_t(et))
                    .unwrap_or(0);
                let TypeKind::Struct { st, .. } = &self.ast.types[ot].kind else {
                    return false;
                };
                let ft = self.ast.structs[*st].fields[node.field_idx as usize].ty;
                self.is_fix(ot)
                    && not_fat_ref(self.ast, ft)
                    && self.speculatable_place(obj, idxok, budget)
            }
            NodeKind::Index { obj, idx } => {
                let in_r = crate::bce::index_in_range_by_type(self.ast, n) || (idxok && node.nobc);
                let is_ref = node
                    .expr_type
                    .is_some_and(|et| matches!(self.ast.types[et].kind, TypeKind::Ref { .. }));
                in_r && !is_ref
                    && self.speculatable_place(obj, idxok, budget)
                    && self.speculatable(idx, idxok, false, budget)
            }
            _ => false,
        }
    }

    pub fn ctl_val_x(&mut self, n: NodeId) -> String {
        let mut t = self.t();
        let mut vt = self.ast.nodes[n].expr_type.expect("ctl_val_x untyped");
        if self.ast.types[vt].is_varint_t() {
            vt = self.ast.int_types[IntStorage::I64 as usize];
        }
        if self.ast.types[vt].is_rel_ref() {
            let sub = self.ast.types[vt].sub().unwrap();
            let opt = self.ast.types[vt].is_optional();
            vt = self.ast.ref_to(sub, self.ast.nodes[n].line, opt);
        }
        self.fixed_local(vt, &mut t, "", false);
        self.gen_any(n, Dst::lvalue(t.clone(), Some(vt)));
        t
    }

    pub fn leaf_any(&mut self, n: NodeId, d: &Dst) {
        if d.k == DstKind::Stack {
            return self.gen_construct(n, &d.s, d.t, &d.lenlv);
        }
        if d.k == DstKind::LValue {
            if self.gen_into_limited(n, d.t.unwrap(), &d.s, true) {
                return;
            }
            let et = self.ast.nodes[n].expr_type.unwrap();
            let k = &self.ast.nodes[n].kind;
            let is_lit = matches!(k, NodeKind::StructLit { .. } | NodeKind::ArrayLit { .. });
            if is_lit && self.has_rel_ref(et) {
                self.fixed_lit_at(n, &d.s);
            } else {
                let xd = self.gen_xd(n, d.t.unwrap());
                self.l(format!("{} = {xd};", d.s));
            }
            return;
        }
        let et = self.ast.nodes[n].expr_type;
        let val = if self.is_resz(et.unwrap()) {
            self.gen_loc(n).s
        } else {
            self.gen_val(n)
        };
        self.l(format!("(void)({val});"));
    }

    pub fn gen_fixed_array_lit(&mut self, al: NodeId) -> String {
        let et = self.ast.nodes[al]
            .expr_type
            .expect("gen_fixed_array_lit untyped");
        if matches!(self.ast.types[et].kind, TypeKind::Slice { .. }) {
            let (cnt, sub, ln) = (
                self.lit_count(al),
                self.ast.types[et].sub().unwrap(),
                self.ast.nodes[al].line,
            );
            if !self.is_fix(sub) {
                self.ast.nodes[al].expr_type = Some(self.ast.array_of(sub, ArrayKind::Var, ln, 0));
                let lv = self.gen_loc(al);
                self.ast.nodes[al].expr_type = Some(et);
                return self.load_loc(lv, et, ln);
            }
            self.ast.nodes[al].expr_type = Some(self.ast.array_of(sub, ArrayKind::Fixed, ln, cnt));
            let av = self.gen_fixed_array_lit(al);
            self.ast.nodes[al].expr_type = Some(et);
            let (t, ct) = (self.t(), self.ct(et, true));
            self.l(format!("{ct} {t} = {{ {av}.e, {cnt} }};"));
            return t;
        }
        let mut tv = self.t();
        let init = if self.has_uninit_slots(et) { "{0}" } else { "" };
        self.fixed_local(et, &mut tv, init, false);
        self.fixed_array_lit_at(al, &tv, false);
        tv
    }
}
