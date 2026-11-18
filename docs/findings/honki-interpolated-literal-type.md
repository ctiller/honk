# honki types an interpolated literal as `u8[:]`

`docs/design/language/03.7-strings.md` (§3.7): an interpolated literal "is
an expression that constructs a fresh string, a `u8[>..]`".
`honki/check/expr.honk` types it `u8[:]`, a fixed-size view.

`tests/errors_tc/cycle_result_block_value.honk` expects §7.8's rejection
("apply calls into its recursive cycle inside the block it calls here,
whose non-fixed-size value would land in a temporary") for a block whose
value is `f"{j}"`. `honki check` exits 0: the block's result is `u8[:]`,
so `honki/check/cycles.honk` sees no non-fixed result.

Fix: type an interpolated literal `u8[>..]` (checking the places that
take it as a slice), or treat a block or call whose value is one as having
a non-fixed result in `cycles.honk`.
