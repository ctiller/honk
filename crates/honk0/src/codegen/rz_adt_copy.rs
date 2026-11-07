//! An explicit copy of a resizable ADT or variant (language §4.1, §3.5): a
//! fresh value with storage of its own. A resizable enum is its tag, then
//! the variant's payload, laid out as a resizable struct's; its header's
//! length counts the tail of the variant it holds.

use crate::ast::*;
use crate::codegen::CodeGen;

impl CodeGen<'_> {
    /// A resizable variant's shape: its fixed prefix's size and its tail's
    /// element type.
    pub fn rz_variant_shape(&self, t: TypeId) -> Option<(i64, TypeId)> {
        let TypeKind::Variant {
            variant: Some(vi), ..
        } = self.ast.types[t].kind
        else {
            return None;
        };
        let ei = self.ei_var(t);
        let en = self.ast.enuminsts[ei].en;
        let fields = &self.ast.enums[en].variants[vi].fields;
        let ftypes = &self.ast.enuminsts[ei].vftypes[vi];
        let last = last_real_field(fields)?;
        if ftypes[..last].iter().flatten().any(|&ft| !self.is_fix(ft)) {
            return None;
        }
        let lo = self.layout_fields(&fields[..last], &ftypes[..last]);
        let (sub, elem) = self.rz_shape(ftypes[last]?)?;
        Some((lo.size + sub, elem))
    }

    /// Copies resizable enum `src` (its bytes, and its tail's length
    /// `src_len`) onto `stk`, setting `lenlv`. False if a variant's shape is
    /// not one honk0 lays out.
    pub fn emit_rz_enum_copy(
        &mut self,
        et: TypeId,
        (src, src_len): (&str, &str),
        stk: &str,
        lenlv: &str,
    ) -> bool {
        let TypeKind::Enum { en, .. } = self.ast.types[et].kind else {
            return false;
        };
        let ei = self.ei_of(et);
        let ts = self.tag_size(en);
        let tag_ct = Self::int_ct(self.tag_store(en), false);
        let nvars = self.ast.enums[en].variants.len();
        let mut shapes = Vec::new();
        for vi in 0..nvars {
            let vt = self.variant_type(et, vi);
            if self.is_resz(vt) {
                let Some(shape) = self.rz_variant_shape(vt) else {
                    return false;
                };
                shapes.push(Some(shape));
            } else {
                shapes.push(None);
            }
        }
        let len = self.t();
        self.l(format!("int64_t {len} = {src_len};"));
        self.l(format!("switch (*({tag_ct} *)({src})) {{"));
        for (vi, shape) in shapes.into_iter().enumerate() {
            let tc = self.tag_const(ei, vi);
            self.l(format!("case {tc}: {{"));
            self.ind += 1;
            let head = match shape {
                Some((prefix, _)) => ts + prefix,
                None => ts + self.variant_layout(ei, vi).size,
            };
            let top = self.top(stk);
            self.l(format!("GS_MEMCPY({top}, {src}, {head});"));
            self.bump(stk, &head.to_string());
            if let Some((_, elem)) = shape {
                self.emit_copy_elems(stk, elem, &format!("({src}) + {head}"), &len);
            }
            self.l("break;");
            self.ind -= 1;
            self.l("}");
        }
        self.l("}");
        self.l(format!("{lenlv} = {len};"));
        true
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
