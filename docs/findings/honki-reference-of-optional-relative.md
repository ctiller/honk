# honki types `&` of an optional relative slot as a reference to it

`docs/design/language/03.8-references.md` (§3.8): "Taking `&` of a
reference returns the stored reference (references to references do not
exist)"; §3.9: "Loading or indexing/iterating a slice of relative storage
yields a plain `T&` or `T?`".

`tests/codegen/relative_reference_of.honk` compares `&s.a`, where `s.a`
is a `Cell&<u8 in Pool.cells>?` field, with `.==`. `honki check` reports
".== needs references to the same type, got Cell&<u8 in
Pool.cells>?& and Cell&" at 61:48 (`honki/check/operators.honk`, the `&`
of an optional relative place).

Fix: `&` of a relative reference or optional place is the plain `T&` or
`T?` it loads, as is a `for &x` binder over relative optional elements.

Past that fix the case stops at 70:40, `cells.index_of(l)` for `let l =
&links[1]` (`&` roots at `links`, not the pool, in
`honki/check/roots.honk` `root`), and then at 75:45, `nodes.index_of(n)`
for a narrowed `let n = &nodes[0].next`, rooted at its own slot.
