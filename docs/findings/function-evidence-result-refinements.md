# Function evidence still checks a return refinement

`docs/design/04.8-evidence-scope.md` limits function evidence to declared or
inherited `ensures` and makes evidence covering no obligation a compile
error. `honki/run/call.honk` instead uses `fd.by` to decide whether a false
return refinement performs `Check::contract`:

```honk
fn f(n: i64) -> (i64 where it > 0) { n } by runtime_check()
program main() / {} { f(0); }
```

The function evidence covers nothing here, so the program should be
rejected; `{ n⚠️ }` is the checked form. Select result-refinement evidence
from the producing expression, check it at the return while its handlers
remain active (`docs/design/language/07.3-returns-and-placement.md`), and
cover explicit and implicit returns.
