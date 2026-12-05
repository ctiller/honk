# Function evidence does not check a body's call precondition

`docs/design/04-proofs-and-lean-kernel.md` §4.1 assigns a function's trailing
evidence to its unproved body obligations, including call preconditions.
The reference does not apply that fallback to this program:

```honk
fn need(x: i64) requires x > 0; {}
fn f() { need(0); } by { runtime_check(); }
program main() / {} { f(); }
```

The reference run exits 6 with `honki: requires violated`, rather than
performing `Check::contract` and exiting 70. Writing evidence directly on
`need(0)` produces exit 70. The concise and braced forms behave identically;
the discrepancy is also present with existing braced syntax.

`honki/run/call.honk` takes call-check evidence from the call's checker
annotation. Align that annotation with the specified function fallback, or
change the prose's evidence scope; add a boundary case for the chosen rule.
