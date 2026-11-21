# honki misses stores a reused nested function's or block's binding makes later in a loop

Language §7.5, §7.6 and §9.2 (Rebinding and loops,
`docs/design/language/09.2-roots-and-depth-check.md`): a loop body is
checked under the state earlier iterations leave, including rebindings
made by nested functions or blocks it calls. `honki check` on these
`tests/errors_tc/` cases:

* `nested_fn_reused_reset`, `null_nested_read_reset_inner_loop`: accepted;
  from the second iteration `h` is bound and the store through it keeps
  a reference into the iteration's `loc` that `bind` pointed `v` at.
  Both store through a narrowed optional (`let x = h; if x { x.r .= v; }`),
  which honki misses even outside a loop
  (`docs/findings/honki-narrowed-optional-store-dest.md`).
* `captured_holder_loop_store`: accepted; the block's next run pushes a
  link into the caller's pool while `cur` names the local array.
* `nested_fn_reused_cycle`: rejected at 28:23 ("returning a reference
  rooted in r", `a` returning its narrowed optional `r` bound to `b`'s
  result); the case expects 35:22, the store of `b(3)`'s result rooted
  at `loc` after `v .= pick(true, loc[0])`.

Fix: re-judge a loop's stores under the roots the nested functions and
blocks it calls leave on the variables they capture (as `loopjudge.honk`
does for the body's own rebindings), and root a narrowed optional `let`
bound to a call at that call's result roots (§7.8, §9.2), including
what a nested callee captures (§7.5). With `struct Cell { v: i64 }`,
`struct K { r: Cell&? }`, `var loc = Cell { v: 1 };` and
`fn g() -> Cell&? { return loc; }` nested beside it, `let r = g();`
must stay rejected (as it is) followed by `if r { keep.push(K { r: r }); }`
in `fn t(keep: K[>..]&)`, by `if r { return r; }` in
`fn t(p: Cell&) -> Cell&`, and in an inner block of `t`.
