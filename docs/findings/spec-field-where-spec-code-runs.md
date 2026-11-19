# What spec code run by `runtime_check()` sees of a `spec` field

`docs/design/04.6-spec-types.md` makes "a `spec` field and each value
given one" spec code, and says each spec type "is erased before code
emission with the spec code that holds it, except where that code runs";
"Where spec code runs (a `runtime_check()` discharge, §4.1), it computes
`int` and `real` exactly". `docs/design/04-proofs-and-lean-kernel.md`
§4.1 makes `spec` fields ghost. Neither says whether a `spec` field
exists where a `runtime_check()` runs spec code: whether a claim (or a
spec function it calls) may read one, and whether `==` on two values of
the struct compares it there.

Case: `tests/proofs/spec_exact_aggregates_and_constants.honk`
(`same_box`: two `Box { n: 1, v: (1 << 70) * k }` values, `spec v: int`,
compared with `==` in a spec function a checked `assert` calls). Both
values agree on `v`, so the case passes whatever `==` does with it.

Evidence: honk0 and honkc erase every `spec` field from struct layouts
and literals before typing (`crates/honk0/src/erase_proofs.rs`,
`honkc/front/erase.honk`), so the run-time `same_box` compares `n` only,
and a checked claim reading `b.v` is not evaluable there ("a ghost name
cannot be evaluated at run time" in honk0).

Options: (a) a `spec` field exists at run time where checked spec code
builds or reads its struct (a run-time layout with it for that code);
(b) checked spec code may not read a `spec` field or compare values
holding one (a compile error); (c) at run time values compare and copy
without their `spec` fields, and reading one is an error.
