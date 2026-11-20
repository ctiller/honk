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
accepted. `index_of`'s argument is rooted by `owner()`
(`honki/check/roots.honk`), which roots a call's reference result at every
place argument and reads no return summary (`honki/check/retroots.honk`);
for `get<T>` the link type is the type argument its written result `T` is
bound to.

The case also writes forms honki abstains on alone: with `Two`, `both<T>`
(`-> T, T`) and `tv: Two<Cell&<u16 in Pool.cells>?>`, `let x, y .=
both(tv);` stops with "does not define this yet: a multi-name `.=` of a
result that is not a plain reference" (its line 98), and `let x:
Cell&<u16 in Pool.cells> = match cells.len { 2 => first(tv), _ => get(l8,
0) };` with "a reference to a temporary" (its line 111). Fix: root such a
result exactly at the pool the caller's instance names, and define those
two forms.
