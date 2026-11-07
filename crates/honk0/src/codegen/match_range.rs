use super::state::*;
use crate::ast::*;

/// The condition for `xs` in `r`, leaving out the lower bound when it is
/// `min`, the matched integer type's least value. A range is half-open and
/// its end fits the type (§8.1), so its last value is never the type's
/// greatest.
pub fn match_range(xs: &str, sct: &str, r: &ArmRange, min: i64) -> String {
    let (lo, hi) = (CodeGen::int_str(r.lo), CodeGen::int_str(r.hi));
    if r.hi == r.lo {
        return format!("{xs} == ({sct}){lo}");
    }
    if r.lo == min {
        format!("{xs} <= ({sct}){hi}")
    } else {
        format!("({xs} >= ({sct}){lo} && {xs} <= ({sct}){hi})")
    }
}
