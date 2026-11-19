# honki takes references copied out of a grow-shrink array as into it

`tests/stdlib/stdlib_sort.honk` (`check_references`) sorts
`refs: (Rec&)[>..<]`, whose elements are references into the grow-only
`pool`, with `stable_sort(refs) { a, b => a.key < b.key }`.
`stdlib/std/sort.honk`'s `stable_sort` copies the slice's elements with
`tmp.append(xs)`. Language §5.2
(`docs/design/language/05.2-grow-shrink-arrays.md`): "References or
slices retrieved from fields, elements, or globals never point into a
grow-shrink array's elements"; the copies point into `pool`, and nothing
is stored that views `refs`.

`honki check` rejects the case at `stdlib/std/sort.honk` 250:16:
"storing a reference into xs, which holds a grow-shrink array: such a
reference lives in a variable, is passed down or returned, and is never
stored". The message comes from `honki/check/captstore.honk`
(`capt_gs_store`), which reports a stored value whose root terms name a
captured grow-shrink variable, here for the copied elements.

Fix: let `capt_gs_store` (and `val_terms` for an appended slice) count a
grow-shrink array's element values as what they hold, which §5.2 says
is never its own storage, and keep the error for a view of the array.
