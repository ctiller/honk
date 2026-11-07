//! `==` on a resizable value (language §4.5): an array by length, then
//! elements; a struct by its prefix members, then its tail.

use crate::ast::*;
use crate::codegen::CodeGen;
use crate::diag::Line;
use crate::token::TType;

impl CodeGen<'_> {
    /// `lhs == rhs` (or `!=`) for resizable operands of type `lt`.
    pub fn rz_eq(&mut self, op: TType, lhs: NodeId, rhs: NodeId, lt: TypeId, ln: Line) -> String {
        let (let_k, ret_k) = (
            std::mem::discriminant(&self.ast.types[self.ast.nodes[lhs].expr_type.unwrap()].kind),
            std::mem::discriminant(&self.ast.types[self.ast.nodes[rhs].expr_type.unwrap()].kind),
        );
        if let_k == ret_k
            && let Some(eq) = self.rz_struct_eq(op, lhs, rhs, lt)
        {
            return eq;
        }
        if let_k == ret_k
            && matches!(
                self.ast.types[lt].kind,
                TypeKind::Struct { .. } | TypeKind::Enum { .. }
            )
            && !self.is_frame_obj(lt)
        {
            return self.rz_walked_eq(op, lhs, rhs, lt, ln);
        }
        if let_k != ret_k || !matches!(self.ast.types[lt].kind, TypeKind::Array { .. }) {
            self.fail(ln, "comparing resizable structs is unsupported");
        }
        let mut la = self.gen_loc(lhs);
        self.deref_if_ref(&mut la);
        let lv = self.array_view(&la);
        let (le, lvn) = (self.t(), self.t());
        let ect = match lv.typedelems {
            true => self.ct(lv.elem.unwrap(), true),
            false => "uint8_t".into(),
        };
        self.l(format!(
            "{ect} *{le} = {};\nint64_t {lvn} = {};",
            lv.elems, lv.len
        ));
        let mut ra = self.gen_loc(rhs);
        self.deref_if_ref(&mut ra);
        let rv = self.array_view(&ra);
        let eq = self.gen_range_eq(lv.elem.unwrap(), &le, &lvn, &rv.elems, &rv.len);
        match op == TType::Eq {
            true => eq,
            false => format!("(uint8_t)(!{eq})"),
        }
    }

    pub fn rz_struct_eq(
        &mut self,
        op: TType,
        lhs: NodeId,
        rhs: NodeId,
        lt: TypeId,
    ) -> Option<String> {
        if !matches!(self.ast.types[lt].kind, TypeKind::Struct { .. }) {
            return None;
        }
        let (prefix, elem) = self.rz_shape(lt)?;
        let members = self.rz_prefix_members(lt);
        // Each side: how to name a prefix member, and the tail's elements
        // and length.
        let fo = self.is_frame_obj(lt);
        let ect = self.ct(elem, true);
        let mut sides = Vec::new();
        for n in [lhs, rhs] {
            let mut lv = self.gen_loc(n);
            self.deref_if_ref(&mut lv);
            if fo {
                let mut obj = if lv.val {
                    lv.s.clone()
                } else {
                    self.fo_view(&lv).s
                };
                // `x == x`: the same object on both sides is read through a
                // pointer, so the C compares two names, which a C compiler
                // takes for a mistake (and a float member may be NaN).
                if sides
                    .first()
                    .is_some_and(|s: &(String, String, String)| s.0 == obj)
                {
                    let (q, sct) = (self.t(), self.ct(lt, true));
                    self.l(format!("{sct} *{q} = &({obj});"));
                    obj = format!("(*{q})");
                }
                let th = self.fo_tail_hdr(lt, &obj);
                sides.push((obj, format!("(({ect} *)({th}.base))"), format!("{th}.len")));
            } else {
                let (p, len) = (self.t(), self.t());
                self.l(format!(
                    "uint8_t *{p} = (uint8_t *)({});\nint64_t {len} = {};",
                    lv.s, lv.lenlv
                ));
                let elems = format!("(({ect} *)({p} + {prefix}))");
                sides.push((p, elems, len));
            }
        }
        let ((a, ae, an), (b, be, bn)) = (sides[0].clone(), sides[1].clone());
        let r = self.t();
        self.l(format!("uint8_t {r} = 1;"));
        for (path, off, ft) in members {
            let ct = self.ct(ft, true);
            let (x, y) = match fo {
                true => (format!("{a}.{path}"), format!("{b}.{path}")),
                false => (
                    format!("(*({ct} *)({a} + {off}))"),
                    format!("(*({ct} *)({b} + {off}))"),
                ),
            };
            let e = self.gen_equality(ft, &x, &y);
            self.l(format!("{r} = {r} && {e};"));
        }
        let e = self.gen_range_eq(elem, &ae, &an, &be, &bn);
        self.l(format!("{r} = {r} && {e};"));
        Some(match op {
            TType::Eq => r,
            _ => format!("(uint8_t)(!{r})"),
        })
    }

    /// `==` on resizable structs whose prefix holds variable-size members
    /// (`u8[]`, `varint`): both images are walked member by member, a
    /// fixed member compared by value (§4.5, floats by IEEE rules), a
    /// variable-size one by its measured bytes, then the tails.
    fn rz_walked_eq(
        &mut self,
        op: TType,
        lhs: NodeId,
        rhs: NodeId,
        lt: TypeId,
        ln: Line,
    ) -> String {
        let mut sides = Vec::new();
        for n in [lhs, rhs] {
            let mut lv = self.gen_loc(n);
            self.deref_if_ref(&mut lv);
            let (p, len) = (self.t(), self.t());
            self.l(format!(
                "uint8_t *{p} = (uint8_t *)({});\nint64_t {len} = {};",
                lv.s, lv.lenlv
            ));
            sides.push((p, len));
        }
        let r = self.t();
        self.l(format!("uint8_t {r} = 1;"));
        let ((a, an), (b, bn)) = (sides[0].clone(), sides[1].clone());
        self.walk_eq(lt, &a, &b, (&an, &bn), &r, ln);
        match op {
            TType::Eq => r,
            _ => format!("(uint8_t)(!{r})"),
        }
    }

    fn walk_eq(&mut self, t: TypeId, a: &str, b: &str, lens: (&str, &str), r: &str, ln: Line) {
        if let TypeKind::Array { sub, .. } = self.ast.types[t].kind {
            let ect = self.ct(sub, true);
            let (ae, be) = (format!("(({ect} *)({a}))"), format!("(({ect} *)({b}))"));
            let e = self.gen_range_eq(sub, &ae, lens.0, &be, lens.1);
            self.l(format!("{r} = {r} && {e};"));
            return;
        }
        if let TypeKind::Enum { en, .. } = self.ast.types[t].kind {
            self.walk_enum_eq(t, en, (a, b), lens, r, ln);
            return;
        }
        let Some((fields, ftypes)) = self.adt_fields(t) else {
            self.fail(ln, "comparing resizable structs is unsupported");
        };
        let Some(last) = last_real_field(&fields) else {
            return;
        };
        for i in 0..last {
            let Some(ft) = ftypes[i].filter(|_| !fields[i].is_pad) else {
                continue;
            };
            let (pa, pb) = (
                self.field_ptr(a, &fields, &ftypes, i),
                self.field_ptr(b, &fields, &ftypes, i),
            );
            let e = self.image_value_eq(ft, &pa, &pb);
            self.l(format!("{r} = {r} && {e};"));
        }
        let Some(tail_t) = ftypes[last] else { return };
        let (ta, tb) = (
            self.field_ptr(a, &fields, &ftypes, last),
            self.field_ptr(b, &fields, &ftypes, last),
        );
        self.walk_eq(tail_t, &ta, &tb, lens, r, ln);
    }

    /// A resizable enum tail (§3.5): equal tags, then the payloads of the
    /// variant both hold (§4.5 "ADTs: compared by tag, then variant
    /// payload").
    fn walk_enum_eq(
        &mut self,
        t: TypeId,
        en: EnumId,
        (a, b): (&str, &str),
        lens: (&str, &str),
        r: &str,
        ln: Line,
    ) {
        let ei = self.ei_of(t);
        let ts = self.tag_size(en);
        let tt = Self::int_ct(self.tag_store(en), true);
        let (ta, tb) = (format!("*({tt} *)({a})"), format!("*({tt} *)({b})"));
        self.l(format!("{r} = {r} && {ta} == {tb};"));
        self.l(format!("if ({r}) switch ({ta}) {{"));
        for vi in 0..self.ast.enums[en].variants.len() {
            let vt = self.variant_type(t, vi);
            let tc = self.tag_const(ei, vi);
            self.l(format!("case {tc}: {{"));
            self.ind += 1;
            let (pa, pb) = (format!("(({a}) + {ts})"), format!("(({b}) + {ts})"));
            if self.is_resz(vt) {
                self.walk_eq(vt, &pa, &pb, lens, r, ln);
            } else {
                let e = self.image_value_eq(vt, &pa, &pb);
                self.l(format!("{r} = {r} && {e};"));
            }
            self.l("break;");
            self.ind -= 1;
            self.l("}");
        }
        self.l("}");
    }

    /// `==` of two values of type `t` held in images at `pa` and `pb`
    /// (`uint8_t *`): a fixed value by value, a variable-size array by its
    /// length and then its elements, a variable-size struct member by member
    /// (§4.5: floats by IEEE rules, so never by bytes). A varint is
    /// compared by its bytes, which are canonical.
    fn image_value_eq(&mut self, t: TypeId, pa: &str, pb: &str) -> String {
        if self.is_fix(t) {
            let ct = self.ct(t, true);
            return self.gen_equality(
                t,
                &format!("(*({ct} *)({pa}))"),
                &format!("(*({ct} *)({pb}))"),
            );
        }
        match self.ast.types[t].kind {
            TypeKind::Array {
                akind: crate::token::ArrayKind::Var,
                sub,
                ..
            } if self.is_fix(sub) => {
                let ls = self.len_store(t);
                let side = |cg: &mut Self, p: &str| {
                    let (n, d) = (cg.t(), cg.t());
                    if ls == crate::token::IntStorage::Varint {
                        cg.l(format!(
                            "int64_t {n} = GS_ULEB_READ({p});\nuint8_t *{d} = (uint8_t *)({p}) + GS_ULEB_SIZE({p});"
                        ));
                    } else {
                        let (ct, sz) = (Self::int_ct(ls, true), Self::int_size(ls));
                        cg.l(format!(
                            "int64_t {n} = (int64_t)*({ct} *)({p});\nuint8_t *{d} = (uint8_t *)({p}) + {sz};"
                        ));
                    }
                    (n, d)
                };
                let ((na, da), (nb, db)) = (side(self, pa), side(self, pb));
                let ect = self.ct(sub, true);
                self.gen_range_eq(
                    sub,
                    &format!("(({ect} *)({da}))"),
                    &na,
                    &format!("(({ect} *)({db}))"),
                    &nb,
                )
            }
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                let ftypes = self.ast.structinsts[si].ftypes.clone();
                let fields = self.ast.structs[self.ast.structinsts[si].st].fields.clone();
                let r = self.t();
                self.l(format!("uint8_t {r} = 1;"));
                for i in 0..fields.len() {
                    let Some(ft) = ftypes[i].filter(|_| !fields[i].is_pad) else {
                        continue;
                    };
                    let (fa, fb) = (
                        self.field_ptr(pa, &fields, &ftypes, i),
                        self.field_ptr(pb, &fields, &ftypes, i),
                    );
                    let e = self.image_value_eq(ft, &fa, &fb);
                    self.l(format!("{r} = {r} && {e};"));
                }
                r
            }
            TypeKind::PrimInt(crate::token::IntStorage::Varint) => {
                let (sa, sb) = (self.size_x(t, pa), self.size_x(t, pb));
                format!("(({sa}) == ({sb}) && gs_memeq({pa}, {pb}, (size_t)({sa})))")
            }
            // Any other variable-size value (`u8[][]`, a variable-mode
            // enum): its walked image comparison.
            _ => {
                let f = self.eq_fn(t);
                format!("{f}((const uint8_t *)({pa}), (const uint8_t *)({pb}))")
            }
        }
    }

    /// The prefix members of resizable struct `t`, outermost first and
    /// down through a resizable struct tail: each one's C member path, byte
    /// offset in the image, and type. Pad fields are left out (§4.5).
    fn rz_prefix_members(&self, t: TypeId) -> Vec<(String, i64, TypeId)> {
        let mut out = Vec::new();
        let (mut cur, mut path, mut base) = (t, String::new(), 0i64);
        while matches!(self.ast.types[cur].kind, TypeKind::Struct { .. }) {
            let si = self.si(cur);
            let ftypes = &self.ast.structinsts[si].ftypes;
            let fields = &self.ast.structs[self.ast.structinsts[si].st].fields;
            let Some(last) = last_real_field(fields) else {
                break;
            };
            let lo = self.layout_fields(&fields[..last], &ftypes[..last]);
            for i in 0..last {
                if let Some(ft) = ftypes[i].filter(|_| !fields[i].is_pad) {
                    let m = Self::sanitize(&fields[i].name);
                    out.push((format!("{path}{m}"), base + lo.offs[i], ft));
                }
            }
            let Some(lt) = ftypes[last] else { break };
            path = format!("{path}{}.", Self::sanitize(&fields[last].name));
            base += lo.size;
            cur = lt;
        }
        out
    }
}
