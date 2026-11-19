# honkc records some spec conversions no case exercises

`docs/design/04.6-spec-types.md` (§4.6, Conversions): each conversion in
the table "is implicit wherever spec code passes, binds, assigns (`=`, a
compound assignment, `++`, `--`), returns, or casts a value; its
obligation, if any, is recorded where a refinement of the same destination
is (targets §5.2)", and "a float | `real` | `is_finite(it)`".
`docs/design/05.2-demands-through-honki.md` (§5.2) places "a spec
conversion (proofs §4.6) of a float operand to `real`" at "the innermost
enclosing destination ... else the operand's first token".

honkc's prover (`honkc/proof/proof_spec_conversions.honk`) now records the
`nat` and machine-integer obligations at a `let`/`var`, an assignment, a
call argument, and a `spec fn`'s `return` or tail, the places the cases
`tests/proofs/spec_int_*_reject.honk`, `spec_nan_*_reject.honk`, and
`spec_return_conversion_reject.honk` name. No case covers, and honkc does
not record:

* the obligation of a checked cast `e as T` in spec code from `int` or
  `nat` to a machine integer `T` (`T.min <= it && it <= T.max`, at the
  `as`);
* the obligation `is_finite(it)` of a float converted to `real` (where a
  float meets a `real` or an integer, or is cast `as real`).

honk0 runs proofs with `--admit` and records neither. Options: add reject
cases with witnesses for each (e.g. `proof p(x: i64) (x + 1) as i64 == x + 1;`
for `x == i64.max`, and a float `NaN` meeting `real`), then implement them
in honkc beside the other conversions; or leave them unrecorded until such
cases exist.
