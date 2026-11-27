# `honki` mis-roots decayed `excl` view-struct results and lacks decay cases

Language §9.7 (`docs/design/language/09.7-inferred-and-declared-rights.md`,
Returns) and §3.8 (`docs/design/language/03.8-references.md`) specify that in
any value context (by-value `let`/`var`, assignment, operand, or by-value
argument) where an `excl T&` result for a copyable fixed-size `T` immediately
decays to a value copy, the `excl` lend ends once copied while any views inside
the copy keep their own roots (§9.2; reference bindings `let r .= f(...)` /
`let r: excl T& = f(...)` keep the lend live).

In `honki/check/destroot.honk:422` (`value_roots`), `g.nres[e] == R_FN &&
!g.nref[e]` skips argument view extraction whenever `f` returns a reference
(`g.nref[e] == true`) and falls back to `break_root` (`vs`), falsely rejecting
`vs.clear()` after `let v = f(excl vs);` when `View` holds a slice into a
distinct buffer `b`. In addition, `tests/` has no acceptance cases pinning
`let r = f(excl a, excl b); b.clear();` (annotated, unannotated, and
view-holding struct forms) alongside `tests/errors_tc/excl_element_result_lend.honk`.
