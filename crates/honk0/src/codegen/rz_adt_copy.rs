//! An explicit copy of a resizable ADT or variant (language §4.1, §3.5): a
//! fresh value with storage of its own. A resizable enum is its tag, then
//! the variant's payload, laid out as a resizable struct's; its header's
//! length counts the tail of the variant it holds.

use crate::ast::*;
use crate::codegen::CodeGen;
use crate::diag::Line;

/// What a resizable image's tail is.
#[derive(Clone, Copy)]
pub enum RzTail {
    /// An array of these elements.
    Elems(TypeId),
    /// A resizable enum of this type.
    Enum(TypeId),
}

impl CodeGen<'_> {
    /// The fields and field types of struct or variant `t`.
    pub fn adt_fields(&self, t: TypeId) -> Option<(Vec<Field>, Vec<Option<TypeId>>)> {
        match self.ast.types[t].kind {
            TypeKind::Struct { .. } => {
                let si = self.si(t);
                let st = &self.ast.structinsts[si];
                Some((self.ast.structs[st.st].fields.clone(), st.ftypes.clone()))
            }
            TypeKind::Variant {
                variant: Some(vi), ..
            } => {
                let ei = self.ei_var(t);
                let en = self.ast.enuminsts[ei].en;
                let fields = self.ast.enums[en].variants[vi].fields.clone();
                Some((fields, self.ast.enuminsts[ei].vftypes[vi].clone()))
            }
            _ => None,
        }
    }

    /// Where the resizable tail of the image at `base` (a `uint8_t *`)
    /// starts, and what it is: an array (its element type) or a resizable
    /// enum (§3.5), whose payload's own tail the header's length counts.
    /// The prefix is walked field by field, so variable-size members
    /// (`u8[]`, `varint`) are measured at run time.
    pub fn rz_tail_at(&mut self, t: TypeId, base: &str) -> Option<(String, RzTail)> {
        match self.ast.types[t].kind {
            TypeKind::Array { sub, .. } => return Some((base.to_string(), RzTail::Elems(sub))),
            TypeKind::Enum { .. } => return Some((base.to_string(), RzTail::Enum(t))),
            _ => {}
        }
        let (fields, ftypes) = self.adt_fields(t)?;
        let last = last_real_field(&fields)?;
        let last_t = ftypes[last]?;
        let at = self.field_ptr(base, &fields, &ftypes, last);
        self.rz_tail_at(last_t, &at)
    }

    /// Copies the resizable value at `src` (whose tail has `len` elements)
    /// onto `stk`: its prefix bytes, then its tail.
    pub fn emit_rz_image_copy(&mut self, t: TypeId, src: &str, len: &str, stk: &str, ln: Line) {
        let b = self.t();
        self.l(format!("uint8_t *{b} = (uint8_t *)({src});"));
        let Some((tail, kind)) = self.rz_tail_at(t, &b) else {
            self.fail(ln, "copying this resizable value is unsupported");
        };
        let (e, pre, top) = (self.t(), self.t(), self.top(stk));
        self.l(format!(
            "uint8_t *{e} = {tail};\nint64_t {pre} = (int64_t)({e} - {b});\nGS_MEMCPY({top}, {b}, (size_t){pre});"
        ));
        self.bump(stk, &pre);
        match kind {
            RzTail::Elems(elem) => self.emit_copy_elems(stk, elem, &e, len),
            RzTail::Enum(et) => self.emit_rz_enum_body(et, (&e, len), stk, ln),
        }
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
        let len = self.t();
        self.l(format!("int64_t {len} = {src_len};"));
        self.emit_rz_enum_body(et, (src, &len), stk, ln);
        self.l(format!("{lenlv} = {len};"));
    }

    /// Copies the bytes of resizable enum `src`, whose tail has `len`
    /// elements, onto `stk`: its tag, then the payload of the variant it
    /// holds.
    fn emit_rz_enum_body(&mut self, et: TypeId, (src, len): (&str, &str), stk: &str, ln: Line) {
        let TypeKind::Enum { en, .. } = self.ast.types[et].kind else {
            unreachable!("a resizable enum copy of a non-enum");
        };
        let ei = self.ei_of(et);
        let ts = self.tag_size(en);
        let tag_ct = Self::int_ct(self.tag_store(en), false);
        let nvars = self.ast.enums[en].variants.len();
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
                self.emit_rz_image_copy(vt, &payload, len, stk, ln);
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
