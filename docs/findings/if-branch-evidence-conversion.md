# Branch evidence does not cover converting an `if`'s value

`docs/design/04.8-evidence-scope.md`: expression evidence covers converting
its value to the place receiving it, a binding among them (`{ n⚠️ }` checks a
refined result). An `if` branch's value is received by the binding the `if`
initializes:

```honk
fn pos(n: i64, c: bool) -> i64 {
    let k: i64 where it > 0 = if c { n⚠️ } else { n⚠️ };
    k
}
```

For `pos(0, false)`, `honki` ends at a hole (an obligation without
`runtime_check()` found false) instead of failing the check (exit 70):
`judge_cover` in `honki/check/evscope.honk` carries a covered tail's coverage
up through blocks only, not through an `if`. `honkc` rejects the program
("failed to prove refinement") and `honk0` runs it with no check.

Fix: carry a covered branch value's coverage to the `if` (and `match`) whose
value it is, and add an acceptance case next to
`tests/proofs/evidence_scope_block_tail_ok.honk`.
