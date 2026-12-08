# Which side of a calc step does evidence before its `;` cover?

`docs/design/language/14.1-statements-and-expressions.md` makes `by` before a
calc step's `;` expression evidence, and proofs §4.8 says what expression
evidence covers. Neither says which expression of the step
`a == b by { ... };` it is on:

* the right side `b`, which honki, honkc and honk0 implement;
* the whole step's operands, `a` and `b`, as the comments in
  `tests/proofs/evidence_scope_calc_operands_*.honk` describe.

The difference matters. With evidence on `b` alone,
`x / y == x by { ... };` leaves the left side's `y != 0` (proofs §4.6) with
no evidence. Also, a step whose first operand is the previous step's right
side would be covered twice.

Question: is the evidence on the step's right side only, or on both of its
operands?
