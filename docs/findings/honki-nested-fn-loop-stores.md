# honki misses stores a reused nested function's or block's binding makes later in a loop

Language §7.5, §7.6 and §9.2 (Rebinding and loops,
`docs/design/language/09.2-roots-and-depth-check.md`): a loop body is
checked under the state earlier iterations leave, including rebindings
made by nested functions or blocks it calls. `honki check` on these
`tests/errors_tc/` cases:

* `null_nested_read_reset_inner_loop`: accepted; the store `x.r .= v`
  is in the nested `store`, whose `x` copies the captured `h`, and
  nothing judges it again at either loop's end, where `bind` has
  pointed `v` into the iteration's `loc` and, from the outer loop's
  second pass, `h` is bound.
* `captured_holder_loop_store`: accepted; the block's next run pushes a
  link into the caller's pool while `cur` names the local array.
* `nested_fn_reused_cycle`: rejected at 28:23 ("returning a reference
  rooted in r", `a` returning its narrowed optional `r` bound to `b`'s
  result); the case expects 35:22. In `fn t(keep: K[>..]&)` declaring
  `var loc = Cell { v: 1 };` and nested `fn g() -> Cell&? { return
  loc; }`, honki accepts `fn a() -> Cell&? { let r = g(); return r; }`
  with `keep.push(K { r: a() });` (and `keep.push(K { r: g() });`,
  which it rejects for `fn g() -> Cell&`), and rejects it with `if r {
  return r; } return null;` only at `return r`: rooting that `r` where its
  call's result is, as the case needs, accepts the second form unless
  honki first roots these results at `loc` (the gap
  `docs/findings/honki-nested-result-captured-root.md` gives for other
  forms) and each form has a reject case.

Fix: re-judge a loop's stores under the roots the nested functions and
blocks it calls leave on the variables they capture (as
`honki/check/loopjudge.honk` does for the body's own rebindings).
