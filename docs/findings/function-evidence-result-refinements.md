# Function evidence still checks a return refinement

`docs/design/04-proofs-and-lean-kernel.md` §4.1 limits function evidence to
declared or inherited `ensures`. `honki/run/call.honk` instead uses `fd.by`
to decide whether a false return refinement performs `Check::contract`:

```honk
fn f(n: i64) -> (i64 where it > 0) { n } by runtime_check()
program main() / {} { f(0); }
```

There is no local evidence for this refinement. The reference interpreter
selects a runtime check from the function proof; the specified outcome is a
proof hole. Conversely, local return evidence must select the check without
requiring any function proof.

Select result-refinement evidence from its producing expression
(`docs/design/04.8-evidence-scope.md`), and check it at the return while its handlers remain active. Cover
both explicit and implicit returns, including a function proof that must
not supply fallback evidence.
