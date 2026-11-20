# honki treats a returned read-only slice as a store into a slot

`docs/design/language/09.5-writability.md` (§9.5): "Return constness
matches the returned expression (read-only if any return path is
read-only, or unconditionally when declared `-> const u8[:]`)".
`tests/codegen/forward_adaptation.honk` returns `gs[1..3]`, a slice of a
`let` global, from a function declared `-> u8[:]`.

`honki check` reports "storing a read-only slice of type const u8[:] in a
slot of type u8[:]" at 69:34: a `T[:]` result is checked as a store
(`honki/check/stmt.honk`, `honki/check/tuples.honk`); only `T&` results
take the returned expression's constness.

`tests/errors_tc/slice_move_source_shrink.honk` returns `b[..]`, `b` a
`let` global, from `-> i64[:]`, and honki stops there (13:53, "expected a
value of type i64[:], got const i64[:]") before the shrink it tests.

Fix: give a `T[:]` result the constness of what it returns, keeping writes
through it rejected. Both cases wait on
`docs/findings/honki-read-only-result-needs-cases.md`: accepting such a
callee is sound only with the reject cases it lists in place.
