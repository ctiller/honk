# Function decreases evidence leaks into its computation

`docs/design/04.8-evidence-scope.md` says a function's `decreases` evidence
covers only its claim, not obligations in computing it. This valid program
is rejected by the reference checker at `runtime_check`, with
`runtime_check cannot discharge a calc step: a step is proof, not code`:

```honk
fn f()
    decreases {
        calc { 1 == 1; }
        0
    } by runtime_check();
{}
program main() / {} { f(); }
```

The step needs only reflexivity; the runtime evidence belongs to the measure.
`honki/check/call.honk` passes the entire clause's `ProofBy` expression to
`scoped_obligations`, whose ordinary expression rule supplies that evidence
to the calculation. The same leak rejects quantified binding and cast
refinements used to compute the measure. An explicit inner `by {}` masks it.

Traverse a function decrease's predicate and evidence separately, as
`honki/check/scoped_obligations.honk` already does for a loop `Contract`.
Keep a passing case that fails when the fix is reverted.
