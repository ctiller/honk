# honki misses shrinks of captured storage in two nested-function shapes

`docs/design/language/07.5-nested-functions.md` and §5.1's captured locals
(`docs/design/language/05.1-grow-only-arrays.md`) make both errors; honki
(`honki/check/roots.honk`, `honki/check/nestcall.honk`) accepts and runs
each, reading freed storage:

* A nested function's returned reference into a captured array is not
  rooted there: in `outer`, `var buf: i64[>..] = [1, 2]; fn first() -> i64&
  { return buf[0]; } let r .= first(); buf.clear(); buf.push(5);
  print(f"{r}");` prints 5.
* A function nested in the caller: in `outer` with `buf`, `fn mid() -> i64
  { fn inner2() -> i64 { buf.clear(); buf.push(42); return 0; } let r .=
  buf[0]; let z = inner2(); return r + z; }` prints 42.

Also, when `other` calls `mid`, which calls `step`, which clears `buf`,
honki reports "cannot call step" at the call of `mid`.

Fix: root such results at the captured variable's declaration, record the
shrink at calls of functions nested in the caller, and name the callee
called; add a rejection case for each.
