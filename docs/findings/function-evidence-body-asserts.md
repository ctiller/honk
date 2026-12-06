# Function evidence does not check a body's assertion

`docs/design/04-proofs-and-lean-kernel.md` §4.1 gives function evidence
unproved body obligations other than call `requires`. An assertion remains
one of those obligations, but this reference run exits 6 at a hole:

```honk
fn f(n: i64) { assert n > 0; } by runtime_check()
program main(args: const u8[:][:]) / {} { f(0); }
```

Putting `by runtime_check()` on the assertion instead exits 70 with
`assert failed`. `honki/check/stmt.honk` marks an assertion checked only
from its own evidence; `honki/run/stmt.honk` uses that mark.

This discrepancy predates the call-precondition scope exception. Either
apply function evidence to assertions or narrow its specified scope, with
acceptance cases for the chosen ownership rule.
