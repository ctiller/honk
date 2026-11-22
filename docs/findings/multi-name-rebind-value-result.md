# `multi_value_reference_results.honk` uses `.=` on a non-reference result

Language §3.8 (`docs/design/language/03.8-references.md`) specifies that every
result of a multi-name `.=` declaration (`let a, b .= f();`) must be a
reference; a non-reference result is a compile error.

`tests/codegen/multi_value_reference_results.honk` (line 113) currently writes
`let rs, rn .= one(sx, sy);` where `one` returns `u8[:]&, i64`. Update line
113 (and update `honki/check/tuples.honk`, `honk0`, and `honkc` to reject
non-reference results in multi-name `.=`), and add a reject case under
`tests/errors_tc/`.
