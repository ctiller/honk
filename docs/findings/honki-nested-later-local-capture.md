# honki resolves a nested function's capture to a later local of its name

`docs/design/language/07.5-nested-functions.md` (lexical resolution): a free
variable resolves at the nested function's declaration and cannot observe a
later local. In `outer` with `var buf: i64[>..] = [1, 2];`, `mid` declares
`fn inner2() -> i64 { buf.clear(); buf.push(42); return 0; }` and then
`var buf: i64[>..] = [9];`, so `inner2` clears `outer`'s `buf`.
`honki/check/nestcall.honk` charges the shrink to `mid`'s later `buf`:

* `let r .= buf[0]; let z = inner2();` after the local (`r` in `mid`'s
  `buf`): honki rejects "cannot call inner2"; honk0 and honkc print 9.
* `let r .= buf[0];` before the local, `let z = inner2();` after it (`r`
  in `outer`'s `buf`): honki runs it and prints 51, reading `r` as 42 from
  the cleared storage; honk0 and honkc reject "cannot call inner2" (§5.1).

Fix: resolve a pending nested body's names against the locals declared
before it; add both as cases.
