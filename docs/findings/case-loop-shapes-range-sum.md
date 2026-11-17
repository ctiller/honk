# Near-minimum range sum has the wrong oracle

`tests/optimizer/loop_shapes.honk` expects `367.7142857142857` for
`shape_sum_range(-9223372036854775807 - 1, -9223372036854775807 + 12)`.
The endpoints are `i64.min` and `i64.min + 13`.

`docs/design/language/06.5-for.md` makes the range half-open, giving 13
terms. Under `docs/design/language/06.2-integer-semantics.md`, `j % 1000`
is the truncating remainder: -808 through -796. Dividing each by `7.0`
and adding in source order gives `-1489.4285714285716`. The case's
`ref_sum_range` computes the same sequence.

Correct stdout's fourth line to `803.0 -1489.4285714285716 0.0`.
