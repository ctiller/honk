# honki rejects `self` in a run appended to its pool, and through a `let` of the pool

Language §3.9 (`docs/design/language/03.9-relative-references.md`) allows
`self` in an `in pool` field "only when constructing directly within
`pool` (`push`, `append`, or element assignment)", and §4.2
(`docs/design/language/04.2-construction-contexts.md`) builds an appended
literal's elements "directly where they reside". With
`struct N<G: Graph> { key: i64, link: N<G>&<u32 in G.nodes> }` and an
`Arena` handler for `Graph`, `honki check` rejects both of these lines
("self initializes N<Graph>&<u32 in Graph.nodes> only in a literal being
built inside Graph.nodes ..."), at `self`:

* `Graph::nodes().append([N<Graph> { key: 1, link: self }]);`
* `let P .= Graph::nodes(); P.push(N<Graph> { key: 1, link: self });`

while it accepts `Graph::nodes().push(N<Graph> { key: 1, link: self })`.
`honki/check/instances.honk` (`self_in_pool`) looks only for the literal
as the call's own argument, and only at a receiver that is the pool
member's call (`pool_at`).

`tests/errors_tc/construct_grow_append_relative.honk` (unlisted) does both
(`P.append([.., N<Graph> { key: bump<Graph>(), link: self }])`) and is
rejected at 18:39 instead of at `bump` (18:60); it then needs the pool
growth judgment `docs/findings/case-pool-growth-under-construction.md`
describes. `tests/typing/appended_literals.honk` (listed) appends such a
run at line 106.

Fix: accept a literal that is an element of an appended array literal,
and a receiver that is a `let` bound by `.=` to the pool member's result.
