# honki: `::f(...)` calls a block's `f` instead of the global one

`docs/design/language/11.1-modules-and-globals.md` §11.1: `::x` starts from
the global namespace, "reaching what inner scopes hide". `honki/check/call.honk`
(`check_call`, `find_nested_fn` on the leaf name, qualification ignored)
takes a block's function first, so with `fn f(x: i64) -> i64 { x + 100 }`
at top level and `fn f(x: i64) -> i64 { x * 3 }` in `program main`,
`::f(1)` prints 3 (honk0: 101).

With the top-level `f` a bodiless demand
(`fn f(x: i64) -> i64;`, or `... requires x > 5;`), `::f(1)` in `main`
calls an unimplemented reachable demand, an error by
`docs/design/04.4-demands-and-evidence.md` §4.4 as
`tests/proofs/demand_unimplemented_fn_reject.honk` has it; honki runs the
block's `f` and prints 3.

Fix: resolve a `::`-qualified call from the global namespace, skipping
nested functions; add an ok case printing the global `f`'s result and a
rejection case calling an unimplemented demand as `::f` beside a block's
`f`.
