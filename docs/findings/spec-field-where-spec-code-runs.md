# honki does not reject `spec` field reads under `runtime_check()`

Proofs §4.6 (`docs/design/04.6-spec-types.md`) specifies that `spec` fields
are erased from runtime layouts even under `runtime_check()`: reading a
`spec` field inside a runtime-checked claim or spec function it calls is a
compile error, and runtime `==` and `copy` ignore `spec` fields (matching
`honk0` and `honkc`).

Update `honki` to reject `spec` field reads in `runtime_check()`-discharged
claims and spec functions, ignore `spec` fields in runtime `==`/`copy`, and
add acceptance cases (including `tests/proofs/spec_exact_aggregates_and_constants.honk`
variants with differing `spec` values and direct `b.v` reads).
