# Stored-array branch shapes

`tests/errors_tc/branch_join_arrays.honk` rejects a value choosing between
stored `i64[3]` and `i64[2]`, claiming an owned result needs one existing
branch type. `docs/design/language/06.4-control-expressions.md` rule 5 instead
requires the minimum array or slice shape demanded by branches and usage;
`docs/design/language/04.2-construction-contexts.md` likewise requires minimum
shape inference for unannotated locals. `i64[]` is a variable-size owned shape
under `docs/design/language/03.3-the-array-family.md`, and
`docs/design/language/04.1-values-and-passing.md` permits implicit fixed-size
copies. None states the test's restriction for stored fixed arrays.

The same restriction appears in
`tests/errors_tc/branch_join_arrays_break.honk`,
`tests/errors_tc/branch_join_arrays_match.honk`,
`tests/errors_tc/branch_join_arrays_param.honk`, and
`tests/errors_tc/param_default_branch_join.honk`.

Clarify whether stored fixed arrays may join through an inferred owned
variable array shape, or whether minimum-shape inference has a restriction
that requires these rejections. Align the affected diagnostics with that
decision: the match's scalar arm and the explicit fixed-size destinations
independently require rejection.
