# honki rejects `index_of` of a link read through a nested component or a parameter

`docs/design/language/03.3-the-array-family.md` (`index_of`) and
`docs/design/language/03.9-relative-references.md`: a self-relative link
points within its storage root, as `tests/storage/relative_elements.honk`
relies on (`let l = t.links[i]; t.nodes.index_of(l)`). honki rejects the
same pattern one level down (`o.n.links[0]` into `o.n.nodes.index_of(l)`,
`o: Outer { n: Nest }`) and through `t: Nest&` in a function, "rooted at l";
honk0 accepts both. `honki/check/indexing.honk`'s `same_var_link` takes only
`v.f` with `v` a non-reference local.
`tests/storage/serialize.honk` (`checked_tsum`) does it through an array
parameter: `for &n in a { let l = n.l; if l { a.index_of(l) ... } }` with
`a: Tree[>..]&` and `l: Tree&<u32>?`; honki rejects it at 436:24, "rooted
at l".
Open: through `t: Nest&` (or `a`) the storage root is the caller's, which may hold
`Node`s outside `t.nodes` that a link in `t.links` reaches (§3.9 "same
enclosing array or storage root"), so honk0's acceptance there may be the
defect; the nested local form has no such doubt.
