# honki types an interpolated literal as `u8[:]`

`docs/design/language/03.7-strings.md` (§3.7): an interpolated literal "is
an expression that constructs a fresh string, a `u8[>..]`".
`honki/check/expr.honk` types it `u8[:]`, a fixed-size view.

Evidence: `fn mk(n: i64) -> u8[:] { return f"n={n}"; }` passes `honki
check`, and `honki run` of `print(mk(4));` stops with "honki: stuck":
the returned view names the temporary the literal built. The same
function returning the array literal `[110, 61]` is rejected at 1:26,
"returning a reference into a temporary" (§9.2,
`docs/design/language/09.2-roots-and-depth-check.md`, Temporaries).
`honki/check/cycles.honk` works around the type for a block value given
into a recursive cycle (`tests/errors_tc/cycle_result_block_value.honk`).

Fix: type an interpolated literal `u8[>..]`, checking the places that
take it as a slice, so a view of one is judged as a view of any other
temporary.
