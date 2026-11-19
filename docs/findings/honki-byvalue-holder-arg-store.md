# honki judges a by-value holder parameter's store only when given a whole local

`honki/check/nestcall.honk` (`held_class_store`) judges `fn f(h2: Holder2,
x: i64&) { h2.h.node.p .= x; }` only when the argument is a whole local.
It accepts each of these, which store an inner `x` into an outer `n`
(`honki run` prints 5 after `x`'s block): `f(w.h2, x)` (a field of a
local), `f(Holder2 { h: h }, x)`, and `fn f(h: Holder, ..)` called as
`f(Holder { node: n }, x)`. It also accepts a view stored the same way,
`fn f(h2: Holder2, x: const u8[:]) { h2.h.node.s = x; }` with `buf[..]`
inner, and the run prints `abc` after `buf`'s block. Language §9.2 Store
(`docs/design/language/09.2-roots-and-depth-check.md`) and §9.5 reject
them.

Fix: collect the storages from the argument expression's records, not only
a whole local, and cover view parameters; add reject cases.
