# `honki` drops secondary/extra roots when a `for` binder is bound to an intermediate `let`

`docs/design/language/05.1-grow-only-arrays.md` (§5.1) and
`09.2-roots-and-depth-check.md` (§9.2) require every stored root carried by a
reference to propagate across reference bindings.

While direct rebinding (`for r in refs { got .= r; }`) carries all secondary
and extra roots of `r`, binding through an intermediate `let`
(`for r in refs { let p: i64& = r; got .= p; }`) loses `r`'s secondary and
extra roots, so `honki check` accepts `buf2.clear()` and `honki run` prints
`99` from reused storage.

Fix: copy `rname2` and `xr` extra roots when initializing a `let`/`var`
reference binding from another reference scope (`honki/check/stmt.honk`), and
add a rejection case.
