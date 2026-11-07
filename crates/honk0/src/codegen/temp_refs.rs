//! A temporary passed down to a const reference parameter (language §9.2):
//! the call materializes it, and the reference names that copy.

use crate::ast::*;
use crate::codegen::CodeGen;
use crate::codegen::state::*;

impl CodeGen<'_> {
    /// The reference value for temporary `n` at a `want` reference, if
    /// typechecking bound one there.
    pub fn temp_ref_arg(&mut self, n: NodeId, want: TypeId) -> Option<String> {
        if !self.ast.surface.temp_refs.contains(&n) {
            return None;
        }
        let TypeKind::Ref { sub, .. } = self.ast.types[want].kind else {
            return None;
        };
        if self.is_resz(sub) {
            let mut stk = String::new();
            let h = self.rz_temp(sub, &mut stk);
            let dst = Dst::stack(stk.clone(), Some(sub), self.rz_len_lv(sub, &h));
            self.gen_any(n, dst);
            let loc = self.rz_temp_loc(sub, &h, &stk);
            let t = self.t();
            self.l(format!(
                "gs_rref {t} = {{ (gs_rhdr *)&{}, {} }};",
                loc.hdr, loc.stk
            ));
            return Some(t);
        }
        if self.is_bytes_t(sub) {
            return Some(self.gen_ptr(n, None));
        }
        let x = self.gen_x(n);
        let v = self.snapshot(sub, &x);
        Some(format!("(&{v})"))
    }
}
