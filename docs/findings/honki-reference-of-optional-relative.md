# `honki` roots `&` of an optional `in pool` link element at the array

`docs/design/language/03.9-relative-references.md` (§3.9): "Loading or
indexing/iterating a slice of relative storage yields a plain `T&` or `T?`
(rooted *exactly* at `pool` for `in pool`)"; §3.8: "Taking `&` of a reference
returns the stored reference".

`root` in `honki/check/roots.honk` roots `&links[i]` at the pool's state
(`link_pool_root` in `honki/check/capstate.honk`) only for non-optional
elements: an optional element's place is typed as the plain optional it loads,
which carries no pool. With `links: (Cell&<u32 in Pool.cells>?)[>..]` and
`cells` the pool's array (`let cells .= Pool::cells();`), both `let l =
&links[1];` and `for &x in links` (`honki/check/stmtfor.honk` `root_loop_ref`)
lose their exact `Pool.cells` root, breaking relative-reference re-stores (§3.9)
and §10.5 `index_of` check elision.

Fix: root both at the elements' pool, as non-optional `&links[i]` is, and add
acceptance cases.
