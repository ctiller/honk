# Block evidence does not reach body obligations

`docs/design/04.8-evidence-scope.md` gives an expression or block's evidence
to its body obligations. `honki/check/expr.honk` annotates a call's requires
only when that call is the direct operand of `ProofBy`; the interpreter's
binding and assertion paths likewise do not inherit enclosing evidence.

```honk
fn need(n: i64) requires n > 0; {}
fn f(n: i64) { { need(n); } by runtime_check() }
program main() / {} { f(0); }
```

An independent run through the existing reference binary ended with status 6,
`honki: requires violated`, rather than `Check::contract` (status 70).
Replacing the body by `need(n) by runtime_check();` produced status 70.
The analogous block around `assert n > 0;` or a refined local binding
also ended at a hole instead of checking the obligation.

Propagate the innermost applicable expression evidence to these obligations,
respecting explicit masks and function boundaries, and add paired cases.
