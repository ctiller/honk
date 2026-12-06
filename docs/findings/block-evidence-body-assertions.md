# Block evidence does not check an enclosed assertion

`docs/design/04-proofs-and-lean-kernel.md` §4.1 says expression evidence
discharges its expression's obligations and directs body obligations to
expression or block evidence. The reference checker does not apply block
evidence to an enclosed assertion:

```honk
fn probe(n: i64) { { assert n == 7; } by runtime_check(); }
program main() / {} { probe(6); }
```

`honki/check/stmt.honk` marks an assertion checked only from its own `by`;
`honki/check/expr.honk` marks the enclosing proof expression, not the
assertion. `honki/run/stmt.honk` therefore selects a hole for the false
assertion. Moving the evidence directly onto `assert` selects its runtime
check.

Propagate enclosing block evidence to assertions and add acceptance cases
for checked assertions, local evidence overriding the block, and function
evidence remaining outside the body.
