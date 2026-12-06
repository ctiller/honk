# Block evidence does not check an enclosed call precondition

`docs/design/04-proofs-and-lean-kernel.md` §4.1 says expression evidence
discharges the expression's obligations. A block expression can contain a
call, but the reference does not check its false precondition here:

```honk
fn need(n: i64) requires n > 0; {}
fn f(n: i64) { { need(n); } by runtime_check(); }
program main(args: const u8[:][:]) / {} { f(0); }
```

The run exits 6 with `requires violated`; moving the evidence directly to
`need(n)` exits 70 with `contract failed`. `honki/check/expr.honk` marks
the call checked only when it is the evidence expression's direct operand.

The prose also says `requires` takes evidence at the call, without stating
whether enclosing expression evidence counts. Define that boundary and
test it: propagate block evidence to the call, or explicitly exclude such
obligations from the enclosing expression's evidence. This ambiguity
predates the function-evidence exception.
