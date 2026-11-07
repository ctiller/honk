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
