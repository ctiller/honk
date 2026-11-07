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
        let si = self.si(lt);
        let ftypes = self.ast.structinsts[si].ftypes.clone();
        let fields = self.ast.structs[self.ast.structinsts[si].st].fields.clone();
        let last = last_real_field(&fields)?;
        let lo = self.layout_fields(&fields[..last], &ftypes[..last]);
        // Each side: how to name a prefix member, and the tail's elements
        // and length.
        let fo = self.is_frame_obj(lt);
        if fo && ftypes[last].is_some_and(|t| self.is_frame_obj(t)) {
            return None;
        }
        let ect = self.ct(elem, true);
        let mut sides = Vec::new();
        for n in [lhs, rhs] {
            let mut lv = self.gen_loc(n);
            self.deref_if_ref(&mut lv);
            if fo {
                let obj = if lv.val {
                    lv.s.clone()
                } else {
                    self.fo_view(&lv).s
                };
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
        for i in 0..last {
            let Some(ft) = ftypes[i].filter(|_| !fields[i].is_pad) else {
                continue;
            };
            let (ct, off) = (self.ct(ft, true), lo.offs[i]);
            let (x, y) = if fo {
                let m = Self::sanitize(&fields[i].name);
                (format!("{a}.{m}"), format!("{b}.{m}"))
            } else {
                (
                    format!("(*({ct} *)({a} + {off}))"),
                    format!("(*({ct} *)({b} + {off}))"),
                )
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
}
