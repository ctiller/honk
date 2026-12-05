# Shadowing cases do not distinguish builtin evidence

`tests/proofs/block_by_shadowed_runtime_check_ok.honk` and
`tests/proofs/block_by_nested_runtime_check_ok.honk` use a quantified
binding refinement to exercise shadowing of `runtime_check`.

An independent mutation removing the shadow still exited 0 under `honk0`:

```honk
program main() / {} {
    { let x: i64 where forall b: bool, it == it = 3; }
        by runtime_check();
}
```

Under `docs/design/04.8-evidence-scope.md` the builtin covers this refinement;
`docs/design/04-proofs-and-lean-kernel.md` forbids checked quantified
obligations. The positive tests currently cannot distinguish correct name
resolution from ignoring this obligation entirely.

Replacing the binding with `assert forall b: bool, b == b;` distinguished
the cases in the independent probe: a user-defined `runtime_check` exited
0, whereas the builtin was rejected at its evidence call for checking a
quantifier. Use that distinction and a rejection counterpart to retain
evidence for the shadowing claim. Compiler lag itself belongs in baselines.
