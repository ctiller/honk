# `honki` checks a refined result after its function returns

`docs/design/language/07.3-returns-and-placement.md` converts a returned
value to its declared type "before leaving its scopes or handlers and before
their deferred actions". `honki/run/call.honk` (`run_body`) performs a
refined result's `Check::contract` only after the body has returned:

```honk
fn f(n: i64) -> (i64 where it > 0) { defer { print("deferred"); } return n⚠️; }
program main() / {} { f(0); }
```

`honki` prints `deferred`, then fails the contract; §7.3 fails it first, and
an unhandled abort does not unwind. Likewise, a `with Abort` handler around
`return n⚠️;` inside `f` does not see the failure: `honki` exits 70 where
`honkc` runs the handler.

Fix: perform the result's check at the `return` (and at a body's tail) while
its scopes and handlers are active, and add cases for both programs.
