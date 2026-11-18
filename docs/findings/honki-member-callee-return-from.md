# honki: return … from in a member body's callee reaches inside the with

Language §7.9 and effects §3.4: a `return … from f` in any function a
handler's member body calls reaches the innermost `f` active outside that
handler's `with`, and the static extent check requires one. `honki`
(`honki/check/extent.honk`, `honki/run/call.honk`) takes the innermost `f`
on the whole call chain instead.

Evidence (`honki run`):

* `handler H(var v: i64) for Mem { fn get() { if v > 50 { bail(); } v } }`,
  `fn bail() { return 7 from outer; }`, `outer` calling `Mem::get()` only
  inside `with H(100)`: no `outer` is active outside the `with`, so the
  program is a compile error; `honki` accepts it and prints `7`.
* `handler G` (plain) and `handler H for Mem { fn get() { bail(); v } }`;
  `go` runs `with G(1) { outer(3, true) }`, which runs
  `with H(100) { r = outer(3, false); }` and returns `r + 1000`, the inner
  call reaching `Mem::get()`: the return belongs to `outer(3, true)`, so
  `go()` is 7; `honki` prints `1007`.

Fix: when the walk in `extent.honk` enters a member body, and when a run
enters one, hide the `f` invocations inside that `with`. Add both programs
as cases (a typecheck rejection and an ok case printing `7`) beside
`tests/effects/fn_member_abort_reject.honk`.
