# `honki` still checks some refined results late

`docs/design/language/07.3-returns-and-placement.md` converts a returned
value to its declared type "before leaving its scopes or handlers and before
their deferred actions". `honki/run/retcheck.honk` does so for a `return` to
the running function and for its body's tail, but not for these forms, which
`run_body` in `honki/run/call.honk` still checks after the body:

- `return m⚠️ from f` in a function nested in `f`, with a false refinement:
  `honki` prints `f`'s deferred output, then ends at a hole, where §7.3 fails
  the `runtime_check()` contract before the defers run;
- `return n⚠️ from f` written in `f` itself, after a `defer`, with a false
  refinement: the same, the deferred output, then a hole (exit 6);
- a body tail `with Abort { effect abort(msg) { unwind 7 } } { n⚠️ }`: the
  check happens after the handler's scope ends, at a hole, so the handler
  never sees the failure;
- a block literal's lexical `return x⚠️` (§7.6): a hole, not a contract
  failure (exit 70).

Fix: check at the `return … from` and at a `with` region's tail while the
scopes are active, with the returned value's evidence, and add a case per
form.
