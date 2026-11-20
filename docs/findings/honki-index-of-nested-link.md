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
honki also rejects a link a `let` loads from a local array's element,
`let n = nodes[0].next; if n { print(f"{nodes.index_of(n)}"); }` with
`var nodes: Node[>..]` and `struct Node { v: i64, next: Node&<u8>? }`
("rooted at n"), while `let n = &nodes[0].next;` there is accepted
(`tests/codegen/relative_reference_of.honk`). §3.9 settles both local
forms (the link points within the local's own storage root), but no
case pins them: an ok case for each (`o.n` and `nodes[0].next`), and a
reject case with the link read out of another local, are needed before
honki changes.
