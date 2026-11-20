# honki roots a call result loaded from an `in pool` link at the argument

`docs/design/language/03.9-relative-references.md` (§3.9): loading an
`in pool` link "yields a plain `T&` or `T?` (rooted *exactly* at `pool`
for `in pool`)"; §9.2 roots a call's result through its callee, and
`index_of` (§3.3) needs that exact root.

`honki check` rejects `tests/codegen/relative_results.honk` at 96:30,
`cells.index_of(get(l8, 2))` with `fn get<T>(a: T[>..]&, i: i64) -> T {
a[i] }` and `l8: (Cell&<u8 in Pool.cells>)[>..]`: "this one is rooted at
l8". A non-generic `fn get(a: (Cell&<u8 in Pool.cells>)[>..]&, i: i64)
-> Cell& { a[i] }` is rejected the same way; `cells.index_of(l8[2])` is
accepted. `honki/check/retroots.honk` has no term for a returned load out
of an `in pool` link, so the result takes the argument's root (`RS_PARAM`).

Fix: a summary term for "exactly the pool p" (kept when every return
gives it), mapped at the call to the pool the caller's instance names.
