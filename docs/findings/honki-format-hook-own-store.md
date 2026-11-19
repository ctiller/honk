# honki misses a format hook's shrink of what its caller stored into the value rendered

`tests/errors_tc/format_shrinks_rendered_adt_stored.honk`: `show` does
`h.r .= I::g();` (a view of `Store`'s `g`) and prints `f"{h}"`, whose
rendering of an `A` inside `h.r` calls `format(out, a: A) / { excl
Store }`, which resets `g`. It expects "cannot call format, which
shrinks Store.g: the interpolated literal runs it in the middle of
rendering h" (31:11). honki accepts it, also with `show` not generic
(`/ { excl Store, Stdio }`, `Store::g()`).

`docs/design/language/05.2-grow-shrink-arrays.md` and
`docs/design/language/03.7-strings.md` (hooks run while the literal is
built) reject the shrink while `h` may refer into `Store.g`; the store
was made by `show` itself, so it is `show`'s to judge. Fix: count a
store the function made into a parameter's storage (`h.r .= I::g()`)
as a view `h` holds when judging a hook's shrink there.
