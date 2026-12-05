# Result refinement evidence through control flow is unspecified

`docs/design/04.8-evidence-scope.md` assigns obligations their innermost
applicable evidence. `tests/proofs/local_runtime_refinement_tail_checked.honk`
applies a tail value's evidence to its destination refinement. Neither says
how to choose that evidence when a branch or `break` produces the value.

The reference gives different outcomes for these functions, each called
from `program main() / {} { f(); }`:

```honk
fn f() -> (i64 where it > 0) {
    (block { break 0 by {}; }) by runtime_check()
}
```

This exits 70. Conversely, this exits 6 with a refinement hole:

```honk
fn f() -> (i64 where it > 0) {
    block { break 0 by runtime_check(); }
}
```

A tail `if true { 0 by runtime_check() } else { 1 }` also produces a hole.
`honki/run/refinement_evidence.honk` follows only `ProofBy` and block tails
when choosing evidence, not the executed value-producing branch or break.

Specify whether a forwarded value's own evidence or the surrounding
construct owns its destination refinement, including masked evidence and
quantifier eligibility; align the reference and acceptance cases with it.
