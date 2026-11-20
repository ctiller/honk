# honki roots `&` of an optional `in pool` link element at the array

`docs/design/language/03.9-relative-references.md` (§3.9): "Loading or
indexing/iterating a slice of relative storage yields a plain `T&` or
`T?` (rooted *exactly* at `pool` for `in pool`)"; §3.8: "Taking `&` of a
reference returns the stored reference".

`root` in `honki/check/roots.honk` roots `&links[i]` at the pool's
state (`link_pool_root` in `honki/check/capstate.honk`) only for
non-optional elements: an optional element's place is typed as the plain
optional it loads, which carries no pool. With
`links: (Cell&<u32 in Pool.cells>?)[>..]` and `cells` the pool's array
(`let cells .= Pool::cells();`), both of these are rejected, ".index_of
needs a reference rooted at the array itself (§3.3); this one is rooted
at links":

* `let l = &links[1]; if l { print(f"{cells.index_of(l)}"); }`;
* `for &x in links { if x { print(f"{cells.index_of(x)}"); } }`
  (`honki/check/stmtfor.honk` roots a `&x` binder at the iterated array,
  `root_loop_ref`).

No acceptance case identifies optional `in pool` elements this way; an
ok case is needed before honki changes.

Fix: root both at the elements' pool, as non-optional `&links[i]` is.
