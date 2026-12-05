# Checked cast and parameter refinements still produce holes

`docs/design/04-proofs-and-lean-kernel.md` requires false refinements covered
by `runtime_check()` to perform `Check::contract` (exit 70). Both programs
instead exit 6 with a proof-hole diagnostic, on main and the change:

```honk
program main() / {} {
    let x = (0 as (i64 where it > 0)) by runtime_check();
}
```

```honk
fn need(n: i64 where it > 0) {}
program main() / {} { need(0) by runtime_check(); }
```

`honki/run/eval.honk` returns a hole for a false cast refinement;
`honki/run/call.honk` does the same for a false parameter refinement before
consulting the call's runtime evidence. Apply the owning evidence at these
sites and add both failing-runtime cases with passing neighbours.
