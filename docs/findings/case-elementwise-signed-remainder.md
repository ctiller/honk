# Compound remainder case expects Euclidean remainder

`tests/codegen/elementwise_compound.honk` initializes `integers` to `[-7, 7]`,
applies `%=` with `[3, -3]`, then asserts that the result is `[2, 1]` at
line 44. `docs/design/language/06.2-integer-semantics.md` now defines `%`
as truncating remainder, so the first element must be `-1`, not `2`.

Both compilers reach and fail this assertion. Change its first expectation
to `-1`; retain the second element, the runtime assertion and the rest of
the aggregate/evaluation-order coverage. Changing the implementation to
produce `2` would contradict the current integer semantics.
