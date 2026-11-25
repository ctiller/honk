# Remove `old(e)` across implementations and tests

`docs/design/04-proofs-and-lean-kernel.md` (§4.1) has removed `old(e)`
(bind `let ep = e;` when the pre-state value is needed).

Evidence: `honki/check/call.honk` still accepts `old(e)` (and `honki run`
gets stuck on `fn mk() -> i64 { let q = 2; old(q) }`); `honk0`, `honkc`, and
existing tests still parse/handle `old(...)`.

Fix: remove `old(e)` from `honk0`, `honkc`, and `honki`, migrate tests using
`old(...)` to explicit pre-state bindings, and verify `old(q)` is rejected as
an unknown function.