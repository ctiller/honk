# Reference evidence does not reach block obligations

`docs/design/04.8-evidence-scope.md` supplies a block's evidence to its
statements, and a call's evidence to argument-evaluation obligations.
`honki/check/expr.honk` checks a `ProofBy` expression before its evidence,
then marks only a directly wrapped call for checked preconditions.
`honki/run/eval.honk` evaluates the wrapped expression without passing
evidence into it. `honki/run/stmt.honk` uses the assertion's own annotation.

Independent probe shapes were:

```honk
fn positive(n: i64) -> i64 requires n > 3; { n }
fn sink(n: i64) {}
fn check(n: i64) {
    { positive(n); } by runtime_check();
    sink(positive(n)) by runtime_check();
    { assert n > 3; } by runtime_check();
}
```

Each statement, tested separately with `n = 2`, exited 70 through `honk0`.
The reference source instead leaves the inner call/assertion annotations
unchecked. This is source inspection, not an observed reference run: the
attempted reference build exited 1 without producing a binary.

Fix the reference's lexical evidence propagation, preserving explicit inner
evidence and function/handler boundaries, and add reference outcomes for
these shapes. The broader expression-evidence claim also predates §4.8.
