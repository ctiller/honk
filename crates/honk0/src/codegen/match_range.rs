use super::state::*;
use crate::ast::*;
use crate::token::IntStorage;

/// The least and greatest value of a matched type, a u64's greatest being -1.
pub fn type_bounds(kind: &TypeKind) -> (i64, i64) {
    match kind {
        TypeKind::PrimInt(IntStorage::U64) => (0, -1),
        TypeKind::PrimInt(s) => int_range(*s),
        TypeKind::PrimBool => (0, 1),
        _ => (i64::MIN, i64::MAX),
    }
}

/// The condition for `xs` in `r`, leaving out a bound the type already
/// holds; `bounds` are the type's own, a u64's maximum being -1.
pub fn match_range(xs: &str, sct: &str, r: &ArmRange, bounds: (i64, i64)) -> String {
    let (lo, hi) = (CodeGen::int_str(r.lo), CodeGen::int_str(r.hi));
    if r.hi == r.lo {
        return format!("{xs} == ({sct}){lo}");
    }
    match (r.lo == bounds.0, r.hi == bounds.1) {
        (true, true) => "1".to_string(),
        (true, false) => format!("{xs} <= ({sct}){hi}"),
        (false, true) => format!("{xs} >= ({sct}){lo}"),
        (false, false) => format!("({xs} >= ({sct}){lo} && {xs} <= ({sct}){hi})"),
    }
}
