use crate::ast::*;
use crate::codegen::CodeGen;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage, TType};

fn check_free_path(ast: &Ast, n: NodeId) -> bool {
    match &ast.nodes[n].kind {
        NodeKind::Ident { .. } => ast.nodes[n].vdef.is_some(),
        NodeKind::Dot { obj, .. } => ast.nodes[n].is_field() && check_free_path(ast, *obj),
        _ => false,
    }
}

impl<'a> CodeGen<'a> {
    pub fn div_x(&mut self, div: bool, s: IntStorage, l: &str, r: &str, line: Line) -> String {
        let pure = |cg: &mut Self, x: &str| -> String {
            let mut c = x.trim();
            while c.len() > 2
                && c.starts_with('(')
                && c.ends_with(')')
                && !c[1..c.len() - 1].contains(['(', ')'])
            {
                c = &c[1..c.len() - 1];
            }
            let is_ident = c.starts_with(|ch: char| ch.is_alphabetic() || ch == '_')
                && c.chars().all(|ch| ch.is_alphanumeric() || ch == '_');
            let is_num = c.starts_with(|ch: char| ch.is_ascii_digit())
                && c.chars()
                    .all(|ch| ch.is_ascii_digit() || matches!(ch, 'u' | 'U' | 'l' | 'L'));
            if is_ident || is_num {
                return c.to_string();
            }
            let t = cg.t();
            cg.l(format!("{} {t} = {x};", Self::int_ct(s, true)));
            t
        };
        let (a, b) = (pure(self, l), pure(self, r));
        let (sfx, largs) = (Self::int_sfx(s), self.loc_args(line));
        if div {
            format!("gs_div_{sfx}({a}, {b}, {largs})")
        } else if s.is_unsigned() {
            format!("gs_mod_{sfx}({a}, {b}, {largs})")
        } else {
            let t = self.t();
            self.l(format!("int64_t {t};"));
            format!("gs_mod_{sfx}({t}, {a}, {b}, {largs})")
        }
    }

    pub fn arith_x(
        &mut self,
        mut op: TType,
        t: TypeId,
        (l, r): (&str, &str),
        line: Line,
        nonneg: bool,
        (lx_in, rx_in): (&str, &str),
    ) -> String {
        op = match op {
            TType::PlusEq => TType::Plus,
            TType::MinusEq => TType::Minus,
            TType::MulEq => TType::Mul,
            TType::DivEq => TType::Div,
            TType::ModEq => TType::Mod,
            TType::AndEq => TType::BitAnd,
            TType::OrEq => TType::BitOr,
            TType::XorEq => TType::Xor,
            TType::ShlEq => TType::Shl,
            TType::ShrEq => TType::Shr,
            _ => op,
        };
        let ct = self.ct(t, true);
        let lx_buf = if lx_in.is_empty() {
            format!("({ct})({l})")
        } else {
            String::new()
        };
        let rx_buf = if rx_in.is_empty() {
            format!("({ct})({r})")
        } else {
            String::new()
        };
        let lx: &str = if lx_in.is_empty() { &lx_buf } else { lx_in };
        let rx: &str = if rx_in.is_empty() { &rx_buf } else { rx_in };
        if let TypeKind::PrimFloat { is_f32 } = self.ast.types[t].kind {
            let fn_m = if is_f32 { "fmodf" } else { "fmod" };
            return match op {
                TType::Plus => format!("({lx} + {rx})"),
                TType::Minus => format!("({lx} - {rx})"),
                TType::Mul => format!("({lx} * {rx})"),
                TType::Div => format!("({lx} / {rx})"),
                TType::Mod => format!("{fn_m}({lx}, {rx})"),
                _ => l.to_string(),
            };
        }
        let s = match self.ast.types[t].kind {
            TypeKind::PrimInt(s) => s,
            _ => panic!("arith_x on non-numeric"),
        };
        let (sfx, ovf) = (Self::int_sfx(s), self.ovf_loc_args(s, line));
        let nowrap = nonneg || crate::ast::types::is_unsigned(s);
        match op {
            TType::Plus if nowrap => format!("({ct})((uint64_t)({lx}) + (uint64_t)({rx}))"),
            TType::Minus if nowrap => format!("({ct})((uint64_t)({lx}) - (uint64_t)({rx}))"),
            TType::Mul if nowrap => format!("({ct})((uint64_t)({lx}) * (uint64_t)({rx}))"),
            TType::Plus => format!("gs_add_{sfx}({l}, {r}{ovf})"),
            TType::Minus => format!("gs_sub_{sfx}({l}, {r}{ovf})"),
            TType::Mul => format!("gs_mul_{sfx}({l}, {r}{ovf})"),
            TType::Div | TType::Mod if !nonneg => self.div_x(op == TType::Div, s, l, r, line),
            TType::Div => format!("({ct})((uint64_t)({lx}) / (uint64_t)({rx}))"),
            TType::Mod => format!("({ct})((uint64_t)({lx}) % (uint64_t)({rx}))"),
            TType::BitAnd => format!("({ct})({lx} & {rx})"),
            TType::BitOr => format!("({ct})({lx} | {rx})"),
            TType::Xor => format!("({ct})({lx} ^ {rx})"),
            TType::Shl => format!("gs_shl_{sfx}({l}, (int64_t)({r}))"),
            TType::Shr if nonneg => {
                let mask = crate::ast::types::int_bits(s) - 1;
                format!("({ct})((uint64_t)({lx}) >> ((int64_t)({r}) & {mask}))")
            }
            TType::Shr => format!("gs_shr_{sfx}({l}, (int64_t)({r}))"),
            _ => l.to_string(),
        }
    }

    pub fn int_str(v: i64) -> String {
        if v == i64::MIN {
            return "(-9223372036854775807LL - 1)".into();
        }
        if v == -2147483648 {
            return "(-2147483647 - 1)".into();
        }
        if v > i32::MAX as i64 || v < i32::MIN as i64 {
            format!("{v}LL")
        } else {
            v.to_string()
        }
    }

    pub fn flt_str(v: f64, f32_mode: bool) -> String {
        if v.is_nan() {
            return "NAN".into();
        }
        if v.is_infinite() || (f32_mode && v.abs() >= (2.0 - 2.0f64.powi(-24)) * 2.0f64.powi(127)) {
            return if v > 0.0 { "INFINITY" } else { "(-INFINITY)" }.into();
        }
        let mut s = format!("{v}");
        if !s.contains('.') && !s.contains('e') && !s.contains('E') {
            s.push_str(".0");
        }
        if f32_mode {
            s.push('f');
        }
        s
    }

    pub fn index_loc(&mut self, mut lv: Loc, idxnode: NodeId, ln: Line, nobc: bool) -> Loc {
        if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
            self.deref_loc(&mut lv);
        }
        let mut v = self.array_view(&lv);
        if self.has_stmts(idxnode) {
            let (elems, len) = (self.t(), self.t());
            let elem_ct = if v.typedelems {
                self.ct(v.elem.unwrap(), true)
            } else {
                "uint8_t".into()
            };
            self.l(format!("{elem_ct} *{elems} = {};", v.elems));
            self.l(format!("int64_t {len} = {};", v.len));
            v.elems = elems;
            v.len = len;
        }
        let idx = if self.locnow && matches!(self.ast.nodes[idxnode].kind, NodeKind::Ident { .. }) {
            let x = self.gen_x(idxnode);
            if !Self::is_c_name(&x) {
                self.snapshot(self.ast.nodes[idxnode].expr_type.unwrap(), &x)
            } else {
                x
            }
        } else {
            self.gen_pure(idxnode)
        };
        let lvt = lv.t.unwrap_or(0);
        if matches!(self.ast.types[lvt].kind, TypeKind::Slice { .. }) {
            let p = self.t();
            let elem = v.elem.unwrap();
            let ct = self.ct(elem, true);
            self.l(format!("{ct} *{p} = {};", v.elems));
            v.elems = p;
        }
        let il_val = match self.ast.nodes[idxnode].kind {
            NodeKind::IntLit { val, .. } => Some(val),
            _ => None,
        };
        let statlen = match self.ast.types[lvt].kind {
            TypeKind::Array {
                akind: ArrayKind::Fixed,
                size,
                ..
            } => size,
            _ => -1,
        };
        let ix = if nobc || (il_val.is_some_and(|v| v >= 0 && statlen >= 0 && v < statlen)) {
            idx
        } else {
            format!("GS_IDX((int64_t)({idx}), {}, {})", v.len, self.loc_args(ln))
        };
        if v.typedelems {
            lv.viaref =
                lv.viaref || matches!(self.ast.types[v.elem.unwrap()].kind, TypeKind::Ref { .. });
            lv.s = format!("{}[{ix}]", v.elems);
            lv.t = v.elem;
            lv.val = true;
            return lv;
        }
        let elem = v.elem.unwrap();
        assert!(self.is_fix(elem));
        let esz = self.fixed_size(elem);
        let is_num = matches!(
            self.ast.types[elem].kind,
            TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }
        );
        if is_num && (esz == 2 || esz == 4 || esz == 8) {
            let mut r = self.bytes_loc(&v.elems, elem, &lv);
            r.s = format!("((({} *)({}))[{ix}])", self.ct(elem, true), v.elems);
            return r;
        }
        self.bytes_loc(&format!("({} + {ix} * {esz})", v.elems), elem, &lv)
    }

    pub fn same_path(&self, a: NodeId, b: NodeId) -> bool {
        let (na, nb) = (&self.ast.nodes[a], &self.ast.nodes[b]);
        if matches!(na.kind, NodeKind::Ident { .. }) {
            return matches!(nb.kind, NodeKind::Ident { .. })
                && na.vdef.is_some()
                && na.vdef == nb.vdef;
        }
        if let (NodeKind::IntLit { val: va, .. }, NodeKind::IntLit { val: vb, .. }) =
            (&na.kind, &nb.kind)
        {
            return va == vb;
        }
        if let (NodeKind::Dot { obj: oa, .. }, NodeKind::Dot { obj: ob, .. }) = (&na.kind, &nb.kind)
        {
            return na.is_field()
                && nb.is_field()
                && na.field_idx == nb.field_idx
                && self.t_eq(
                    self.ast.nodes[*oa].expr_type.unwrap_or(0),
                    self.ast.nodes[*ob].expr_type.unwrap_or(0),
                )
                && self.same_path(*oa, *ob);
        }
        false
    }

    pub fn leading_check(&self, arm: Option<NodeId>) -> Option<NodeId> {
        let stmts = match &self.ast.nodes[arm?].kind {
            NodeKind::Block { stmts, .. } if !stmts.is_empty() => stmts,
            _ => return None,
        };
        let mut p = match self.ast.nodes[stmts[0]].kind {
            NodeKind::Assign { lhs, .. } => lhs,
            _ => return None,
        };
        while let NodeKind::Dot { obj, .. } = self.ast.nodes[p].kind {
            if !self.ast.nodes[p].is_field() {
                return None;
            }
            p = obj;
        }
        let (obj, idx) = match self.ast.nodes[p].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return None,
        };
        if self.ast.nodes[p].nobc
            || self.fillvalues.contains_key(&p)
            || !check_free_path(self.ast, obj)
        {
            return None;
        }
        if matches!(self.ast.nodes[idx].kind, NodeKind::Ident { .. })
            && self.ast.nodes[idx].vdef.is_some()
        {
            return Some(p);
        }
        let at = match self.ast.nodes[obj]
            .expr_type
            .map(|t| &self.ast.types[t].kind)
        {
            Some(TypeKind::Ref { sub, .. }) => Some(*sub),
            _ => self.ast.nodes[obj].expr_type,
        };
        let is_fix = at.is_some_and(|t| self.ast.types[t].is_array_kind(ArrayKind::Fixed));
        if matches!(self.ast.nodes[idx].kind, NodeKind::IntLit { .. }) && at.is_some() && !is_fix {
            Some(p)
        } else {
            None
        }
    }

    pub fn same_check(&self, a: Option<NodeId>, b: Option<NodeId>) -> bool {
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        let (NodeKind::Index { obj: oa, idx: ia }, NodeKind::Index { obj: ob, idx: ib }) =
            (&self.ast.nodes[a].kind, &self.ast.nodes[b].kind)
        else {
            return false;
        };
        self.same_path(*oa, *ob)
            && self.same_path(*ia, *ib)
            && self.t_eq(
                self.ast.nodes[*oa].expr_type.unwrap_or(0),
                self.ast.nodes[*ob].expr_type.unwrap_or(0),
            )
    }

    pub fn emit_hoisted_check(&mut self, ta: NodeId, ea: NodeId, c: &str) {
        let (t_obj, t_idx) = match self.ast.nodes[ta].kind {
            NodeKind::Index { obj, idx } => (obj, idx),
            _ => return,
        };
        let mut lv = self.gen_loc(t_obj);
        while matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
            self.deref_loc(&mut lv);
        }
        let v = self.array_view(&lv);
        let idx = self.gen_pure(t_idx);
        let (tf, ef) = (
            self.loc_file(self.ast.nodes[ta].line),
            self.loc_file(self.ast.nodes[ea].line),
        );
        let (tl, el) = (
            self.loc_line(self.ast.nodes[ta].line),
            self.loc_line(self.ast.nodes[ea].line),
        );
        let file = if tf == ef {
            tf
        } else {
            format!("({c}) ? {tf} : {ef}")
        };
        let line = if tl == el {
            tl
        } else {
            format!("({c}) ? {tl} : {el}")
        };
        self.l(format!(
            "(void)GS_IDX((int64_t)({idx}), {}, {file}, {line});",
            v.len
        ));
    }

    pub fn gen_loc(&mut self, n: NodeId) -> Loc {
        if let Some(lv) = self.fillvalues.get(&n).cloned() {
            return lv;
        }
        let kind = self.ast.nodes[n].kind.clone();
        let vdef = self.ast.nodes[n].vdef;
        let is_field = self.ast.nodes[n].is_field();
        let n_line = self.ast.nodes[n].line;
        let n_nobc = self.ast.nodes[n].nobc;
        let et_opt = self.ast.nodes[n].expr_type;
        if matches!(kind, NodeKind::Ident { .. }) {
            return self.var_loc(vdef.expect("Ident node without vdef in gen_loc"));
        }
        if let NodeKind::Dot { obj, .. } = kind
            && is_field
        {
            let mut lv = self.gen_loc(obj);
            if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
                self.deref_loc(&mut lv);
            }
            let mut ml = self.member_loc(lv, n);
            if !self.fieldviews.is_empty() {
                self.use_field_view(n, &mut ml);
            }
            return ml;
        }
        if let NodeKind::Index { obj, idx } = kind {
            let mut lv = self.gen_loc(obj);
            if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
                self.deref_loc(&mut lv);
            }
            return self.index_loc(lv, idx, n_line, n_nobc);
        }
        if let NodeKind::Unary {
            op: TType::BitAnd,
            expr: child,
        } = kind
        {
            let cnode = &self.ast.nodes[child];
            let is_place = matches!(
                cnode.kind,
                NodeKind::Ident { .. } | NodeKind::Dot { .. } | NodeKind::Index { .. }
            );
            let non_ref = cnode
                .expr_type
                .is_some_and(|t| !matches!(self.ast.types[t].kind, TypeKind::Ref { .. }));
            if is_place && non_ref {
                return self.gen_loc(child);
            }
        }
        let et = et_opt.expect("gen_loc on untyped node");
        if self.is_resz(et) {
            return self.gen_rz_tmp(n);
        }
        let mut lv = Loc {
            t: Some(et),
            ..Default::default()
        };
        if self.is_bytes_t(et) {
            lv.s = self.gen_ptr(n, Some(&mut lv.stk));
        } else {
            let (mut t, gx) = (self.t(), self.gen_x(n));
            self.fixed_local(et, &mut t, &gx, false);
            lv.s = t;
            lv.val = true;
        }
        lv
    }

    pub fn gen_loc_now(&mut self, n: NodeId) -> Loc {
        let saved = self.locnow;
        self.locnow = !self.has_stmts(n);
        let lv = self.gen_loc(n);
        self.locnow = saved;
        lv
    }

    pub fn quiet_value(&self, n: NodeId) -> bool {
        let node = &self.ast.nodes[n];
        if matches!(node.kind, NodeKind::Ident { .. }) {
            return node.vdef.is_some() && node.expr_type.is_some_and(|t| self.is_fix(t));
        }
        let lit = matches!(
            node.kind,
            NodeKind::IntLit { .. }
                | NodeKind::FltLit { .. }
                | NodeKind::BoolLit(_)
                | NodeKind::NullLit
        );
        lit || self.speculatable(n, false, false, &mut 16)
    }

    pub fn stable_dest(&self, mut n: NodeId) -> bool {
        let fixed = |t: Option<TypeId>| -> Option<TypeId> {
            let ty = match self.ast.types[t?].kind {
                TypeKind::Ref {
                    sub,
                    len_storage: None,
                    ..
                } => sub,
                TypeKind::Ref { .. } => return None,
                _ => t?,
            };
            self.is_fix(ty).then_some(ty)
        };
        loop {
            let node = &self.ast.nodes[n];
            if let NodeKind::Dot { obj, .. } = node.kind {
                if !node.is_field() || fixed(self.ast.nodes[obj].expr_type).is_none() {
                    return false;
                }
                n = obj;
            } else if let NodeKind::Index { obj, idx } = node.kind {
                let Some(at_t) = fixed(self.ast.nodes[obj].expr_type) else {
                    return false;
                };
                if !self.ast.types[at_t].is_array_kind(ArrayKind::Fixed)
                    || self.fillvalues.contains_key(&n)
                {
                    return false;
                }
                let size = match self.ast.types[at_t].kind {
                    TypeKind::Array { size, .. } => size,
                    _ => -1,
                };
                let il = match self.ast.nodes[idx].kind {
                    NodeKind::IntLit { val, .. } => val,
                    _ => -1,
                };
                if !node.nobc && (il < 0 || il >= size) {
                    return false;
                }
                n = obj;
            } else {
                return matches!(node.kind, NodeKind::Ident { .. });
            }
        }
    }

    pub fn bytes_temp(&mut self, stk: &mut String) -> String {
        *stk = self.alloc_stk(false);
        let base = self.t();
        let top = self.top(stk);
        self.l(format!("uint8_t *{base} = {top};"));
        self.save_base(false, stk, &base);
        base
    }

    pub fn rz_temp(&mut self, t: TypeId, stk: &mut String) -> String {
        self.emit_core_types();
        *stk = self.alloc_stk(false);
        let h = self.t();
        if self.is_frame_obj(t) {
            let ct = self.ct(t, true);
            self.l(format!("{ct} {h};"));
            let tail = self.fo_tail_hdr(t, &h);
            self.save_base(false, stk, &format!("{tail}.base"));
        } else {
            let top = self.top(stk);
            self.l(format!("gs_rhdr {h} = {{ {top}, 0 }};"));
            self.save_base(false, stk, &format!("{h}.base"));
        }
        h
    }

    pub fn rz_len_lv(&self, t: TypeId, h: &str) -> String {
        if self.is_frame_obj(t) {
            h.to_string()
        } else {
            format!("{h}.len")
        }
    }

    pub fn rz_temp_loc(&mut self, t: TypeId, h: &str, stk: &str) -> Loc {
        let mut loc = Loc {
            t: Some(t),
            stk: stk.to_string(),
            hdr: h.to_string(),
            ..Default::default()
        };
        if self.is_frame_obj(t) {
            loc.val = true;
            loc.s = h.to_string();
        } else {
            loc.s = format!("{h}.base");
            loc.lenlv = format!("{h}.len");
        }
        loc
    }

    pub fn gen_rz_tmp(&mut self, n: NodeId) -> Loc {
        let t = self.ast.nodes[n]
            .expr_type
            .expect("gen_rz_tmp on untyped node");
        let mut stk = String::new();
        let h = self.rz_temp(t, &mut stk);
        let dst = Dst::stack(stk.clone(), Some(t), self.rz_len_lv(t, &h));
        self.gen_any(n, dst);
        self.rz_temp_loc(t, &h, &stk)
    }

    pub fn member_loc(&mut self, lv: Loc, d: NodeId) -> Loc {
        let field_idx = self.ast.nodes[d].field_idx;
        assert!(field_idx >= 0);
        self.field_loc_at(lv, field_idx as usize)
    }

    pub fn field_loc_at(&mut self, mut lv: Loc, fieldidx: usize) -> Loc {
        let lvt = lv.t.expect("field_loc_at on untyped Loc");
        if let TypeKind::Struct { st, .. } = self.ast.types[lvt].kind {
            let si = self.si(lvt);
            let is_root = self.ast.structs[st].is_root;
            let fields = self.ast.structs[st].fields.clone();
            let ftypes = self.ast.structinsts[si].ftypes.clone();
            let ft = ftypes[fieldidx].expect("field type missing");
            let fname = Self::sanitize(&fields[fieldidx].name);
            let s = format!("{}.{fname}", lv.s);
            if is_root {
                if let Some(ro) = lv.rootowner {
                    return self.var_loc(self.ast.vardefs[ro].components[fieldidx]);
                }
                assert!(lv.val);
                let ref_ft = self.ast.ref_to(ft, self.ast.nodes[0].line, false);
                let is_resz_arr =
                    matches!(self.ast.types[ft].kind, TypeKind::Array { .. }) && self.is_resz(ft);
                lv.lenroot = if is_resz_arr {
                    format!("{s}.hdr")
                } else {
                    String::new()
                };
                lv.viaref = lv.viaref || matches!(self.ast.types[ft].kind, TypeKind::Ref { .. });
                lv.t = Some(ref_ft);
                lv.val = true;
                lv.s = s;
                self.deref_loc(&mut lv);
                return lv;
            }
            if lv.val {
                let is_resz_ft = self.is_resz(ft);
                let is_fo = self.is_frame_obj(ft);
                lv.t = Some(ft);
                lv.val = !is_resz_ft || is_fo;
                lv.hdr = if is_resz_ft { s.clone() } else { String::new() };
                lv.s = if is_resz_ft && !is_fo {
                    format!("{s}.base")
                } else {
                    s
                };
                lv.lenlv = if is_resz_ft && !is_fo {
                    format!("{}.len", lv.hdr)
                } else {
                    String::new()
                };
                lv.viaref = lv.viaref || matches!(self.ast.types[ft].kind, TypeKind::Ref { .. });
                return lv;
            }
            let ptr = self.field_ptr(&lv.s, &fields, &ftypes, fieldidx);
            return self.bytes_loc(&ptr, ft, &lv);
        }
        let (en, var_idx) = match self.ast.types[lvt].kind {
            TypeKind::Variant { adt, variant, .. } => match self.ast.types[adt].kind {
                TypeKind::Enum { en, .. } => (en, variant.expect("variant index missing")),
                _ => panic!("Variant adt not Enum"),
            },
            _ => self.fail(Line::default(), "internal: field of a non-struct location"),
        };
        let ei = self.ei_var(lvt);
        let vfields = self.ast.enums[en].variants[var_idx].fields.clone();
        let ftypes = self.ast.enuminsts[ei].vftypes[var_idx].clone();
        let ft = ftypes[fieldidx].expect("variant field ty missing");
        if lv.val {
            lv.s = format!("{}.{}", lv.s, Self::sanitize(&vfields[fieldidx].name));
            lv.viaref = lv.viaref || matches!(self.ast.types[ft].kind, TypeKind::Ref { .. });
            lv.t = Some(ft);
            lv
        } else {
            let ptr = self.field_ptr(&lv.s, &vfields, &ftypes, fieldidx);
            self.bytes_loc(&ptr, ft, &lv)
        }
    }

    pub fn is_ctl(&self, n: NodeId) -> bool {
        matches!(
            self.ast.nodes[n].kind,
            NodeKind::IfExpr { .. }
                | NodeKind::MatchExpr { .. }
                | NodeKind::Block { .. }
                | NodeKind::EarlyBlock(_)
                | NodeKind::LoopExpr { .. }
                | NodeKind::InlineBlock { .. }
        )
    }

    pub fn load_loc(&mut self, mut lv: Loc, et: TypeId, ln: Line) -> String {
        let lvt = lv.t.unwrap_or(0);
        if matches!(self.ast.types[lvt].kind, TypeKind::Ref { .. })
            && !matches!(self.ast.types[et].kind, TypeKind::Ref { .. })
        {
            self.deref_loc(&mut lv);
            return self.load_loc(lv, et, ln);
        }
        if self.ast.types[lvt].is_rel_ref() {
            let (opt, sub) = match self.ast.types[lvt].kind {
                TypeKind::Ref { optional, sub, .. } => (optional, sub),
                _ => (false, 0),
            };
            let (faddr, off) = self.rel_parts(&lv);
            let org = self.rel_origin(lvt, &faddr);
            let (ov, p) = (self.t(), self.t());
            self.l(format!("int64_t {ov} = {off};"));
            self.l(format!(
                "uint8_t *{p} = {};",
                if opt {
                    format!("{ov} ? {org} + {ov} : NULL")
                } else {
                    format!("{org} + {ov}")
                }
            ));
            assert!(!self.is_resz(sub));
            return if self.is_bytes_t(sub) {
                p
            } else {
                format!("(({} *){p})", self.ct(sub, true))
            };
        }
        if matches!(self.ast.types[et].kind, TypeKind::Slice { .. })
            && matches!(self.ast.types[lvt].kind, TypeKind::Array { .. })
        {
            let (v, t, et_sub) = (
                self.array_view(&lv),
                self.t(),
                self.ast.types[et].sub().unwrap(),
            );
            let dp = if v.typedelems && self.is_bytes_t(et_sub) {
                format!("(uint8_t *)({})", v.elems)
            } else if !v.typedelems && !self.is_bytes_t(et_sub) {
                format!("({} *)({})", self.ct(et_sub, true), v.elems)
            } else {
                v.elems
            };
            let ct_et = self.ct(et, true);
            self.l(format!("{ct_et} {t} = {{ {dp}, {} }};", v.len));
            return t;
        }
        if !lv.val {
            assert!(self.is_bytes_t(lvt));
            if matches!(
                self.ast.types[lvt].kind,
                TypeKind::PrimInt(IntStorage::Varint)
            ) {
                return format!("gs_zig_read({})", lv.s);
            }
            return if self.is_fix(et) && !self.t_eq(lvt, et) {
                self.adapt_to_fixed(lv, et, ln)
            } else {
                lv.s
            };
        }
        let is_sl_arr = matches!(self.ast.types[lvt].kind, TypeKind::Slice { .. })
            || (matches!(self.ast.types[lvt].kind, TypeKind::Array { .. }) && !self.t_eq(lvt, et));
        let is_var_enum = matches!(self.ast.types[et].kind, TypeKind::Enum { .. })
            && matches!(self.ast.types[lvt].kind, TypeKind::Variant { .. });
        if (self.is_static_limited(et) && is_sl_arr) || is_var_enum {
            return self.adapt_to_fixed(lv, et, ln);
        }
        lv.s
    }
}
