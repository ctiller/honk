use std::fmt::Write;

use crate::ast::*;
use crate::codegen::CodeGen;
use crate::codegen::state::*;
use crate::diag::Line;
use crate::token::{ArrayKind, IntStorage, TType};

fn diff_kind(a: &TypeKind, b: &TypeKind) -> bool {
    std::mem::discriminant(a) != std::mem::discriminant(b)
}

impl<'a> CodeGen<'a> {
    pub fn gen_ptr(&mut self, n: NodeId, mut stkout: Option<&mut String>) -> String {
        let et = self.ast.nodes[n].expr_type.expect("gen_ptr untyped");
        assert!(!self.is_resz(et));
        if let Some(ref mut so) = stkout {
            so.clear();
        }
        if let Some(loc) = self.fillvalues.get(&n).cloned() {
            if let Some(so) = stkout {
                *so = loc.stk;
            }
            return loc.s;
        }
        let mut path = None;
        match self.ast.nodes[n].kind {
            NodeKind::Ident { .. } | NodeKind::Index { .. } => path = Some(n),
            NodeKind::Dot { .. } if self.ast.nodes[n].is_field() => path = Some(n),
            NodeKind::Unary {
                op: TType::BitAnd,
                expr,
            } => path = Some(expr),
            _ => {}
        }
        if let Some(p) = path {
            let mut lv = self.gen_loc(p);
            if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
                self.deref_loc(&mut lv);
            }
            if !matches!(self.ast.types[et].kind, TypeKind::Array { .. })
                || self.t_eq(lv.t.unwrap_or(0), et)
            {
                if let Some(so) = stkout {
                    *so = lv.stk;
                }
                assert!(!lv.val);
                return lv.s;
            }
            let mut stk = String::new();
            let base = self.bytes_temp(&mut stk);
            self.construct_from_loc(lv, et, &stk, "", self.ast.nodes[n].line);
            if let Some(so) = stkout {
                *so = stk;
            }
            return base;
        }
        if matches!(self.ast.nodes[n].kind, NodeKind::StrLit { .. })
            && self.ast.types[et].is_array_kind(ArrayKind::Var)
        {
            return self.gen_str_bytes(n);
        }
        let mut stk = String::new();
        let base = self.bytes_temp(&mut stk);
        let mut d = Dst::discard();
        d.k = DstKind::Stack;
        d.s = stk.clone();
        d.t = Some(et);
        self.gen_any(n, d);
        if let Some(so) = stkout {
            *so = stk;
        }
        base
    }

    pub fn str_raw(&mut self, v: &[u8]) -> String {
        if let Some(s) = self.strdata.get(v) {
            return s.clone();
        }
        let count = self.strdata.len();
        let name = self.unique(format!("gs_str{count}"));
        let (sz, cs) = Self::bytes_init(v);
        self.pdata
            .push_str(&format!("static const uint8_t {name}[{sz}] = {cs};\n"));
        let expr = format!("((uint8_t *){name})");
        self.strdata.insert(v.to_vec(), expr.clone());
        expr
    }

    pub fn blob_raw(&mut self, v: &[u8]) -> String {
        if let Some(s) = self.blobdata.get(v) {
            return s.clone();
        }
        let count = self.blobdata.len();
        let name = self.unique(format!("gs_blob{count}"));
        let sz = if v.is_empty() { 1 } else { v.len() };
        let _ = write!(self.pdata, "static const uint8_t {name}[{sz}] = {{");
        for (i, &b) in v.iter().enumerate() {
            if i % 24 == 0 {
                self.pdata.push_str("\n   ");
            }
            let _ = write!(self.pdata, " {b},");
        }
        // C99 has no empty initializer; an empty blob holds one unused 0.
        if v.is_empty() {
            self.pdata.push_str(" 0");
        }
        self.pdata.push_str("\n};\n");
        let expr = format!("((uint8_t *){name})");
        self.blobdata.insert(v.to_vec(), expr.clone());
        expr
    }

    pub fn gen_str_bytes(&mut self, s: NodeId) -> String {
        let et = self.ast.nodes[s].expr_type.expect("gen_str_bytes untyped");
        assert!(
            matches!(self.ast.types[et].kind, TypeKind::Array { .. })
                && self.ast.types[et].is_array_kind(ArrayKind::Var)
        );
        let val = match self.ast.nodes[s].kind {
            NodeKind::StrLit { ref val, .. } => val.clone(),
            _ => panic!("gen_str_bytes not StrLit"),
        };
        let m = self.mangle(et);
        let key = (m, val.clone());
        if let Some(expr) = self.strval.get(&key) {
            return expr.clone();
        }
        let ls = self.len_store(et);
        let count = self.strval.len();
        let name = self.unique(format!("gs_strv{count}"));
        if ls == IntStorage::Varint {
            let mut lenbuf = [0u8; 10];
            let mut v = val.len() as u64;
            let mut enc = Vec::new();
            let mut nn = 0;
            loop {
                lenbuf[nn] = (v & 0x7f) as u8;
                v >>= 7;
                if v != 0 {
                    lenbuf[nn] |= 0x80;
                }
                nn += 1;
                if v == 0 {
                    break;
                }
            }
            enc.extend_from_slice(&lenbuf[..nn]);
            enc.extend_from_slice(&val);
            let (elen, cs) = Self::bytes_init(&enc);
            self.pdata
                .push_str(&format!("static const uint8_t {name}[{elen}] = {cs};\n"));
        } else {
            let ict = Self::int_ct(ls, false);
            let vlen = val.len();
            let (sz, cs) = Self::bytes_init(&val);
            self.pdata.push_str(&format!("static const struct {{ {ict} len; uint8_t s[{sz}]; }} {name} = {{ {vlen}, {cs} }};\n"));
        }
        let expr = format!("((uint8_t *)&{name})");
        self.strval.insert(key, expr.clone());
        expr
    }

    pub fn operand_t(&self, t: TypeId) -> TypeId {
        if self.ast.types[t].is_plain_ref() {
            self.ast.types[t].sub().unwrap()
        } else {
            t
        }
    }

    pub fn gen_val(&mut self, n: NodeId) -> String {
        let n_et = self.ast.nodes[n].expr_type.expect("gen_val untyped");
        let et = self.operand_t(n_et);
        if et != n_et {
            return self.gen_xd(n, et);
        }
        if self.is_bytes_t(et) {
            self.gen_ptr(n, None)
        } else {
            self.gen_x(n)
        }
    }

    pub fn gen_pure_val(&mut self, n: NodeId) -> String {
        let et = self.operand_t(self.ast.nodes[n].expr_type.expect("gen_pure_val untyped"));
        if self.is_bytes_t(et) {
            let p = self.t();
            let gp = self.gen_ptr(n, None);
            self.l(format!("uint8_t *{p} = (uint8_t *)({gp});"));
            p
        } else {
            let v = self.gen_val(n);
            self.snapshot(et, &v)
        }
    }

    pub fn gen_operand_val(&mut self, n: NodeId, later: bool) -> String {
        let et = self.operand_t(
            self.ast.nodes[n]
                .expr_type
                .expect("gen_operand_val untyped"),
        );
        if later || self.is_bytes_t(et) {
            return self.gen_pure_val(n);
        }
        let x = self.gen_val(n);
        if self.has_stmts(n) && !Self::is_c_name(&x) {
            return self.snapshot(et, &x);
        }
        let k = &self.ast.types[et].kind;
        if matches!(k, TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }) {
            let ct = self.ct(et, true);
            format!("({ct})({x})")
        } else {
            x
        }
    }

    pub fn is_c_name(x: &str) -> bool {
        let mut chars = x.chars();
        match chars.next() {
            Some(c) if c.is_alphabetic() || c == '_' => {
                chars.all(|c| c.is_alphanumeric() || c == '_')
            }
            _ => false,
        }
    }

    pub fn has_stmts(&self, n: NodeId) -> bool {
        if matches!(
            self.ast.nodes[n].kind,
            NodeKind::Call { .. } | NodeKind::StrLit { .. }
        ) || self.is_ctl(n)
        {
            return true;
        }
        match self.ast.nodes[n].kind {
            NodeKind::Unary { expr, .. }
            | NodeKind::Dot { obj: expr, .. }
            | NodeKind::AsCast { expr, .. } => self.has_stmts(expr),
            NodeKind::Binary { lhs, rhs, .. }
            | NodeKind::Index { obj: lhs, idx: rhs }
            | NodeKind::RangeExpr { lo: lhs, hi: rhs } => {
                self.has_stmts(lhs) || self.has_stmts(rhs)
            }
            NodeKind::ArrayLit { ref elems, .. } => elems.iter().any(|&e| self.has_stmts(e)),
            NodeKind::StructLit { ref inits, .. } => inits.iter().any(|fi| self.has_stmts(fi.val)),
            _ => false,
        }
    }

    pub fn gen_equality(&mut self, lt: TypeId, l: &str, r: &str) -> String {
        if matches!(self.ast.types[lt].kind, TypeKind::Slice { .. }) {
            self.gen_slice_eq(lt, l, r)
        } else {
            self.eq_x(lt, l, r)
        }
    }

    pub fn gen_slice_eq(&mut self, st: TypeId, l: &str, r: &str) -> String {
        let sub = self.ast.types[st].sub().expect("slice sub missing");
        self.gen_range_eq(
            sub,
            &format!("{l}.data"),
            &format!("{l}.len"),
            &format!("{r}.data"),
            &format!("{r}.len"),
        )
    }

    pub fn gen_range_eq(&mut self, elem: TypeId, ae: &str, an: &str, be: &str, bn: &str) -> String {
        let t = self.t();
        self.l(format!("uint8_t {t} = {an} == {bn};"));
        self.l(format!("if ({t}) {{"));
        self.ind += 1;
        if self.scalar_eq(elem) && self.bitwise_eq(elem) {
            let fsz = self.fixed_size(elem);
            self.l(format!(
                "{t} = gs_memeq({ae}, {be}, (size_t)(({an}) * {fsz}));"
            ));
        } else if self.is_fix(elem) {
            let (pa, pb, iv) = (self.t(), self.t(), self.t());
            let ct = self.ct(elem, true);
            self.l(format!("const {ct} *{pa} = (const {ct} *)({ae});"));
            self.l(format!("const {ct} *{pb} = (const {ct} *)({be});"));
            let eq = self.eq_x(elem, &format!("{pa}[{iv}]"), &format!("{pb}[{iv}]"));
            self.l(format!(
                "for (int64_t {iv} = 0; {t} && {iv} < ({an}); {iv}++)"
            ));
            self.l(format!("    {t} = {eq};"));
        } else {
            let (pa, pb, iv) = (self.t(), self.t(), self.t());
            self.l(format!(
                "const uint8_t *{pa} = (const uint8_t *)({ae}), *{pb} = (const uint8_t *)({be});"
            ));
            self.l(format!(
                "for (int64_t {iv} = 0; {t} && {iv} < ({an}); {iv}++) {{"
            ));
            self.ind += 1;
            let ef = self.eq_fn(elem);
            self.l(format!("{t} = {ef}({pa}, {pb});"));
            let sa = self.size_x(elem, &pa);
            let sb = self.size_x(elem, &pb);
            self.l(format!("{pa} += {sa}; {pb} += {sb};"));
            self.ind -= 1;
            self.l("}");
        }
        self.ind -= 1;
        self.l("}");
        t
    }

    pub fn gen_elemwise_into(
        &mut self,
        t: TypeId,
        op: TType,
        line: Line,
        (l, r): (&str, &str),
        dst: &str,
        (lscalar, rscalar): (bool, bool),
    ) {
        use TType::*;
        let o = match op {
            Plus | PlusEq => Some(" + "),
            Minus | MinusEq => Some(" - "),
            Mul | MulEq => Some(" * "),
            Div | DivEq => Some(" / "),
            _ => None,
        };
        let vec_info =
            o.and_then(|op_str| self.vec_shape(t).map(|shape| (op_str, shape.0, shape.1)));
        if let Some((op_str, is_f32, n)) = vec_info {
            self.l("#if GS_VEC");
            let a = self.vec_operand(t, is_f32, l, lscalar);
            let b = self.vec_operand(t, is_f32, r, rscalar);
            let vt = Self::vec_type(is_f32, n);
            let vla = Self::vec_load(&vt, n, &a, lscalar);
            let vlb = Self::vec_load(&vt, n, &b, rscalar);
            self.l(format!("GS_VST({vt}, &({dst}), {vla}{op_str}{vlb});"));
            self.l("#else");
        }
        let mut leaf = |cg: &mut Self, tt: TypeId, path: &str| -> String {
            let a = format!("({l}){}", if lscalar { "" } else { path });
            let c = format!("({r}){}", if rscalar { "" } else { path });
            cg.arith_x(op, tt, (&a, &c), line, false, (&a, &c))
        };
        self.gen_elemwise_leaves(t, dst, &mut leaf);
        if vec_info.is_some() {
            self.l("#endif");
        }
    }

    pub fn gen_elemwise_neg_into(&mut self, t: TypeId, line: Line, x: &str, dst: &str) {
        let vec_info = self.vec_shape(t);
        if let Some((is_f32, n)) = vec_info {
            self.l("#if GS_VEC");
            let a = self.vec_operand(t, is_f32, x, false);
            let vt = Self::vec_type(is_f32, n);
            let vla = Self::vec_load(&vt, n, &a, false);
            self.l(format!("GS_VST({vt}, &({dst}), -{vla});"));
            self.l("#else");
        }
        let mut leaf = |cg: &mut Self, tt: TypeId, path: &str| -> String {
            let a = format!("({x}){path}");
            if matches!(cg.ast.types[tt].kind, TypeKind::PrimFloat { .. }) {
                format!("(-{a})")
            } else if let TypeKind::PrimInt(s) = cg.ast.types[tt].kind {
                let sfx = Self::int_sfx(s);
                let ovf = cg.ovf_loc_args(s, line);
                format!("gs_neg_{sfx}({a}{ovf})")
            } else {
                panic!("gen_elemwise_neg_into on non-numeric leaf")
            }
        };
        self.gen_elemwise_leaves(t, dst, &mut leaf);
        if vec_info.is_some() {
            self.l("#endif");
        }
    }

    pub fn vec_shape(&self, t: TypeId) -> Option<(bool, i64)> {
        if self.fixed_size(t) > 64 {
            return None;
        }
        let mut n = 0i64;
        let mut is_f32_opt: Option<bool> = None;
        let mut ok = true;

        fn rec(
            cg: &CodeGen,
            tt: TypeId,
            n: &mut i64,
            is_f32_opt: &mut Option<bool>,
            ok: &mut bool,
        ) {
            if !*ok {
                return;
            }
            match cg.ast.types[tt].kind {
                TypeKind::PrimFloat { is_f32 } => {
                    match *is_f32_opt {
                        None => *is_f32_opt = Some(is_f32),
                        Some(prev) if prev != is_f32 => {
                            *ok = false;
                            return;
                        }
                        _ => {}
                    }
                    *n += 1;
                    if *n > 16 {
                        *ok = false;
                    }
                }
                TypeKind::Struct { .. } => {
                    let si = cg.si(tt);
                    let st = cg.ast.structinsts[si].st;
                    for i in 0..cg.ast.structs[st].fields.len() {
                        if !cg.ast.structs[st].fields[i].is_pad
                            && let Some(ft) = cg.ast.structinsts[si].ftypes[i]
                        {
                            rec(cg, ft, n, is_f32_opt, ok);
                        }
                    }
                }
                TypeKind::Array {
                    akind: ArrayKind::Fixed,
                    sub,
                    size,
                    ..
                } => {
                    if size > 16 {
                        *ok = false;
                        return;
                    }
                    for _ in 0..size {
                        rec(cg, sub, n, is_f32_opt, ok);
                    }
                }
                _ => {
                    *ok = false;
                }
            }
        }

        rec(self, t, &mut n, &mut is_f32_opt, &mut ok);
        let is_f32 = is_f32_opt?;
        if !ok || !(n == 2 || n == 4 || n == 8 || n == 16) {
            return None;
        }
        let bytes = n * if is_f32 { 4 } else { 8 };
        if (bytes == 16 || bytes == 32 || bytes == 64) && self.fixed_size(t) == bytes {
            Some((is_f32, n))
        } else {
            None
        }
    }

    pub fn vec_type(is_f32: bool, n: i64) -> String {
        format!("gs_v{}_{n}", if is_f32 { "f32" } else { "f64" })
    }

    pub fn vec_operand(&mut self, t: TypeId, is_f32: bool, x: &str, scalar: bool) -> String {
        let v = self.t();
        if scalar {
            let ect = if is_f32 { "float" } else { "double" };
            self.l(format!("{ect} {v} = ({ect})({x});"));
        } else {
            let ct = self.ct(t, true);
            self.l(format!("{ct} {v} = {x};"));
        }
        v
    }

    pub fn vec_load(vt: &str, n: i64, v: &str, scalar: bool) -> String {
        if !scalar {
            format!("GS_VLD({vt}, &{v})")
        } else {
            let lanes = (0..n).map(|_| v).collect::<Vec<_>>().join(", ");
            format!("(({vt}){{ {lanes} }})")
        }
    }

    pub fn gen_elemwise_leaves<F: FnMut(&mut Self, TypeId, &str) -> String>(
        &mut self,
        t: TypeId,
        dst: &str,
        mut leaf: F,
    ) {
        fn rec<'a, F: FnMut(&mut CodeGen<'a>, TypeId, &str) -> String>(
            cg: &mut CodeGen<'a>,
            tt: TypeId,
            dst: &str,
            path: &str,
            leaf: &mut F,
        ) {
            match cg.ast.types[tt].kind {
                TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. } => {
                    let val = leaf(cg, tt, path);
                    cg.l(format!("{dst}{path} = {val};"));
                }
                TypeKind::Struct { .. } => {
                    let si = cg.si(tt);
                    let st = cg.ast.structinsts[si].st;
                    let ftypes = cg.ast.structinsts[si].ftypes.clone();
                    let fnames: Vec<(bool, String)> = cg.ast.structs[st]
                        .fields
                        .iter()
                        .map(|f| (f.is_pad, CodeGen::sanitize(&f.name)))
                        .collect();
                    for (i, (is_pad, fname)) in fnames.into_iter().enumerate() {
                        if !is_pad && let Some(ft) = ftypes[i] {
                            let subpath = format!("{path}.{fname}");
                            rec(cg, ft, dst, &subpath, leaf);
                        }
                    }
                }
                TypeKind::Array {
                    akind: ArrayKind::Fixed,
                    sub,
                    size,
                    ..
                } => {
                    let iv = cg.t();
                    cg.l(format!("for (int64_t {iv} = 0; {iv} < {size}; {iv}++) {{"));
                    cg.ind += 1;
                    let subpath = format!("{path}.e[{iv}]");
                    rec(cg, sub, dst, &subpath, leaf);
                    cg.ind -= 1;
                    cg.l("}");
                }
                _ => panic!("gen_elemwise_leaves on non-elemwise type"),
            }
        }

        rec(self, t, dst, "", &mut leaf);
    }

    pub fn elemwise_operands(&mut self, b: NodeId) -> (String, String) {
        let (lhs, rhs) = match self.ast.nodes[b].kind {
            NodeKind::Binary { lhs, rhs, .. } => (lhs, rhs),
            _ => panic!("elemwise_operands not Binary"),
        };
        let is_scalar = |cg: &CodeGen, n: NodeId| -> bool {
            let t = cg.operand_t(cg.ast.nodes[n].expr_type.unwrap_or(0));
            matches!(
                cg.ast.types[t].kind,
                TypeKind::PrimInt(_) | TypeKind::PrimFloat { .. }
            )
        };
        let l = if is_scalar(self, lhs) {
            self.gen_pure_val(lhs)
        } else if self.has_stmts(rhs) {
            let gv = self.gen_val(lhs);
            let mut lt = self.t();
            let ot = self.operand_t(self.ast.nodes[lhs].expr_type.unwrap_or(0));
            self.fixed_local(ot, &mut lt, &gv, false);
            lt
        } else {
            self.gen_val(lhs)
        };
        let r = if is_scalar(self, rhs) {
            self.gen_pure_val(rhs)
        } else {
            self.gen_val(rhs)
        };
        (l, r)
    }

    pub fn gen_elemwise(&mut self, b: NodeId, l: &str, r: &str) -> String {
        let et = self.ast.nodes[b].expr_type.expect("gen_elemwise untyped");
        let (op, lhs, rhs) = match self.ast.nodes[b].kind {
            NodeKind::Binary { op, lhs, rhs } => (op, lhs, rhs),
            _ => panic!("gen_elemwise not Binary"),
        };
        let mut tv = self.t();
        self.fixed_local(et, &mut tv, "", false);
        let lt = self.operand_t(self.ast.nodes[lhs].expr_type.unwrap_or(0));
        let rt = self.operand_t(self.ast.nodes[rhs].expr_type.unwrap_or(0));
        let lscalar = diff_kind(&self.ast.types[lt].kind, &self.ast.types[et].kind);
        let rscalar = diff_kind(&self.ast.types[rt].kind, &self.ast.types[et].kind);
        self.gen_elemwise_into(
            et,
            op,
            self.ast.nodes[b].line,
            (l, r),
            &tv,
            (lscalar, rscalar),
        );
        tv
    }

    pub fn gen_slice(&mut self, se: NodeId, into: &str) -> String {
        let (obj, lo_opt, hi_opt, lo_from_end, hi_from_end) = match self.ast.nodes[se].kind {
            NodeKind::SliceExpr {
                obj,
                lo,
                hi,
                lo_from_end,
                hi_from_end,
            } => (obj, lo, hi, lo_from_end, hi_from_end),
            _ => panic!("gen_slice not SliceExpr"),
        };
        let mut lv = self.gen_loc(obj);
        if matches!(self.ast.types[lv.t.unwrap_or(0)].kind, TypeKind::Ref { .. }) {
            self.deref_loc(&mut lv);
        }
        let mut v = self.array_view(&lv);
        let elem_t = v.elem.expect("ArrView elem missing");
        let elems = self.t();
        let ct_str = if v.typedelems {
            self.ct(elem_t, true)
        } else {
            "uint8_t".to_string()
        };
        self.l(format!("{ct_str} *{elems} = {};", v.elems));
        v.elems = elems;
        let lenv = self.t();
        self.l(format!("int64_t {lenv} = {};", v.len));

        let lo = if let Some(b) = lo_opt {
            let x = self.gen_x(b);
            if lo_from_end {
                format!("({lenv} - ({x}))")
            } else {
                x
            }
        } else {
            "0".to_string()
        };
        let lov = self.t();
        self.l(format!("int64_t {lov} = {lo};"));

        let hi = if let Some(b) = hi_opt {
            let x = self.gen_x(b);
            if hi_from_end {
                format!("({lenv} - ({x}))")
            } else {
                x
            }
        } else {
            lenv.clone()
        };
        let hiv = self.t();
        self.l(format!("int64_t {hiv} = {hi};"));

        if !self.ast.nodes[se].nobc {
            let largs = self.loc_args(self.ast.nodes[se].line);
            self.l(format!(
                "if ({lov} < 0 || {hiv} < {lov} || {hiv} > {lenv}) gs_checkfail(2, {lov}, {hiv}, {lenv}, GS_E_SLICE, {largs});"
            ));
        }

        let expr_t = self.ast.nodes[se].expr_type.unwrap_or(0);
        let et = if matches!(self.ast.types[expr_t].kind, TypeKind::Slice { .. }) {
            expr_t
        } else {
            self.ast.slice_of(elem_t, self.ast.nodes[se].line)
        };

        let (data, len) = if self.is_fix(elem_t) {
            let dp = if v.typedelems {
                v.elems
            } else {
                let ct = self.ct(elem_t, true);
                format!("({ct} *)({})", v.elems)
            };
            (format!("{dp} + {lov}"), format!("{hiv} - {lov}"))
        } else {
            (v.elems, lenv)
        };

        if !into.is_empty() {
            self.l(format!("{into}.data = {data}; {into}.len = {len};"));
            return into.to_string();
        }
        let t = self.t();
        let ect = self.ct(et, true);
        self.l(format!("{ect} {t} = {{ {data}, {len} }};"));
        t
    }
}
