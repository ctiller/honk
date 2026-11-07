//! An explicit copy of a resizable ADT or variant (language §4.1, §3.5): a
//! fresh value with storage of its own. A resizable enum is its tag, then
//! the variant's payload, laid out as a resizable struct's; its header's
//! length counts the tail of the variant it holds.

use crate::ast::*;
use crate::codegen::CodeGen;
use crate::diag::Line;

impl CodeGen<'_> {
    /// The first tail element of the resizable image at `base` (a
    /// `uint8_t *`) and the tail's element type: the prefix is walked field
    /// by field, so variable-size members (`u8[]`, `varint`) are measured
    /// at run time. None if the tail is not an array honk0 lays out.
    pub fn rz_tail_at(&mut self, t: TypeId, base: &str) -> Option<(String, TypeId)> {
        let (fields, ftypes) = match self.ast.types[t].kind {
            TypeKind::Array { sub, .. } => return Some((base.to_string(), sub)),
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                let st = &self.ast.structinsts[si];
                (self.ast.structs[st.st].fields.clone(), st.ftypes.clone())
            }
            TypeKind::Variant {
                variant: Some(vi), ..
            } => {
                let ei = self.ei_var(t);
                let en = self.ast.enuminsts[ei].en;
                let fields = self.ast.enums[en].variants[vi].fields.clone();
                (fields, self.ast.enuminsts[ei].vftypes[vi].clone())
            }
            _ => return None,
        };
        let last = last_real_field(&fields)?;
        let last_t = ftypes[last]?;
        let at = self.field_ptr(base, &fields, &ftypes, last);
        self.rz_tail_at(last_t, &at)
    }

    /// Copies the resizable value at `src` (whose tail has `len` elements)
    /// onto `stk`: its prefix bytes, then its tail's elements.
    pub fn emit_rz_image_copy(&mut self, t: TypeId, src: &str, len: &str, stk: &str, ln: Line) {
        let b = self.t();
        self.l(format!("uint8_t *{b} = (uint8_t *)({src});"));
        let Some((tail, elem)) = self.rz_tail_at(t, &b) else {
            self.fail(ln, "copying this resizable value is unsupported");
        };
        let (e, pre, top) = (self.t(), self.t(), self.top(stk));
        self.l(format!(
            "uint8_t *{e} = {tail};\nint64_t {pre} = (int64_t)({e} - {b});\nGS_MEMCPY({top}, {b}, (size_t){pre});"
        ));
        self.bump(stk, &pre);
        self.emit_copy_elems(stk, elem, &e, len);
    }

    /// Copies resizable enum `src` (its bytes, and its tail's length
    /// `src_len`) onto `stk`, setting `lenlv`.
    pub fn emit_rz_enum_copy(
        &mut self,
        et: TypeId,
        (src, src_len): (&str, &str),
        stk: &str,
        lenlv: &str,
        ln: Line,
    ) {
        let TypeKind::Enum { en, .. } = self.ast.types[et].kind else {
            unreachable!("a resizable enum copy of a non-enum");
        };
        let ei = self.ei_of(et);
        let ts = self.tag_size(en);
        let tag_ct = Self::int_ct(self.tag_store(en), false);
        let nvars = self.ast.enums[en].variants.len();
        let len = self.t();
        self.l(format!("int64_t {len} = {src_len};"));
        self.l(format!("switch (*({tag_ct} *)({src})) {{"));
        for vi in 0..nvars {
            let vt = self.variant_type(et, vi);
            let tc = self.tag_const(ei, vi);
            self.l(format!("case {tc}: {{"));
            self.ind += 1;
            let top = self.top(stk);
            self.l(format!("GS_MEMCPY({top}, {src}, {ts});"));
            self.bump(stk, &ts.to_string());
            let payload = format!("(({src}) + {ts})");
            if self.is_resz(vt) {
                self.emit_rz_image_copy(vt, &payload, &len, stk, ln);
            } else {
                let sz = match self.is_fix(vt) {
                    true => self.variant_layout(ei, vi).size.to_string(),
                    false => self.size_x(vt, &payload),
                };
                let top = self.top(stk);
                self.l(format!("GS_MEMCPY({top}, {payload}, (size_t)({sz}));"));
                self.bump(stk, &sz);
            }
            self.l("break;");
            self.ind -= 1;
            self.l("}");
        }
        self.l("}");
        self.l(format!("{lenlv} = {len};"));
    }

    /// A resizable scrutinee's bytes and its tail's length.
    pub fn rz_scrutinee(&mut self, sn: NodeId, et: TypeId) -> (String, String) {
        let mut lv = self.gen_loc(sn);
        self.deref_if_ref(&mut lv);
        let len = self.rz_len_lv(et, &lv.hdr);
        let t = self.t();
        self.l(format!("uint8_t *{t} = (uint8_t *)({});", lv.s));
        (t, len)
    }

    /// A by-value variant parameter of a resizable scrutinee `p`, bound as a
    /// match binder is: a header over the payload in place (§8.2, §3.5).
    pub fn rz_payload_arg(&mut self, p: &str, ts: i64, len: &str) -> [String; 2] {
        self.emit_core_types();
        let (stk, h) = (self.alloc_stk(false), self.t());
        self.l(format!("gs_rhdr {h} = {{ ({p} + {ts}), {len} }};"));
        [h, stk]
    }
}
