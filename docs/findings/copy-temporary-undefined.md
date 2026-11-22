# honki accepts `copy` on arithmetic, string literal, and projected rvalue temporaries

Language §4.2 (`docs/design/language/04.2-construction-contexts.md`) specifies
that `copy(x)` rejects any rvalue temporary (§4.1: literals, call results,
constructing expressions, operator results, or projections of them).

`honki/check/decls.honk` (`fresh_temp`) currently rejects only non-reference
calls, array literals, and struct literals, accepting `copy(a + 1)`,
`copy("abc")`, and `copy(mk().a)` (whereas `honk0` rejects them as "copy of a
temporary: the value is fresh already"). Fix `honki` to reject all §4.1
rvalue temporaries in `copy(...)` and add reject cases under `tests/errors_tc/`.
