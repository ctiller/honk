# Bitwise rejection cases point at the left operand

`docs/rules/review.md` requires rejection coordinates to land on the token
named by the message. The six `tests/typing/bitwise_bool_*_reject.honk`
cases instead point at `x`: binary cases declare 12:37 (the operator is
12:39), and compound cases declare 12:41 (the operator is 12:43).
For example, `tests/typing/bitwise_bool_and_assign_reject.honk` names
`operator &=` but selects `x`.

`honki/check/operators.honk` and `honki/check/rebind.honk` report the
expression's starting position. `honk0 check` reproduces the declared
coordinates, so matching its output does not establish the intended
operator position. Locate the offending operator in the checkers and
update all six coordinate oracles to 39 or 43 respectively.
