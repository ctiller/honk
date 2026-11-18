# Where a spec conversion's obligation is recorded when no refinement is

`docs/design/04.6-spec-types.md` records a conversion's obligation "where a
refinement of the same destination is (targets §5.2)", and
`docs/design/05.2-demands-through-honki.md` places refinements of a `let`
or `var`, an assignment, a cast, and a callee's parameters. Two conversions
§4.6 makes have no such row:

* a returned value converted to the result type (`spec fn tri(n: nat) ->
  nat { ... n + tri(n - 1) }`: `int` to `nat`, obligation `it >= 0`); a
  result type's refinement has no §5.2 row either;
* a float operand meeting a `real` (`(a + b) - (a as real + b)`: `b`
  converts with obligation `is_finite(b)`), which has no destination.

`honki/check/floats.honk` (`conv`) records each at the innermost `let`,
`var`, assignment or call whose value it is checking, else at the
converted expression's first token: in `let r: real = (a / 0.0) + x;`
the operand's `is_finite` obligation is recorded at the `let`, as the
binding's refinement would be. No text names either position.

Fix: name the position for each in §5.2 (candidates: the `return` or the
body's tail; the operand, or the operator token), or say these
conversions carry no recorded obligation.
