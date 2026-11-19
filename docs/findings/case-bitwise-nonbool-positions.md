# Non-Boolean bitwise rejection oracles still select the operand

Two rejection cases name an operator but fix the position of its left operand:

| Case | Declared position | Operator position |
|---|---|---|
| `tests/coverage/tce_bitand_float_operand.honk` | 14:13 (`x`) | 14:15 (`&`) |
| `tests/errors_tc/elementwise_compound_bitwise.honk` | 13:5 (`a`) | 13:7 (`&=`) |

```honk
    let z = x & 2;
    a &= [3, 4];
```

`docs/rules/review.md` requires rejection coordinates to select the token
named by the message; `docs/design/07.2-diagnostics.md` counts columns from 1.
The six `tests/typing/bitwise_bool_*_reject.honk` cases already select the
operator. No rule gives float or array operands a different position policy.

At main `c035733b`, all three implementations reject the two inputs at their
currently declared operand positions with the intended messages.
`honki/check/operators.honk` uses `op_between` only for Boolean bitwise
operands; `honki/check/rebind.honk` likewise retains the expression position
for the array compound assignment. Agreement with these oracles therefore
does not establish the required operator location.

Fix: review changing the two columns to 15 and 7, and make the reference
checker report the operator for these inputs. Retain their programs,
rejections, messages and counterparts; align the compilers with that contract.
