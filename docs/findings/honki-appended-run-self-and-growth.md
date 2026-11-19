# honki rejects `self` in a run appended to a pool, and through a `let` of it

`tests/errors_tc/construct_grow_append_relative.honk` (unlisted) appends
`[N<Graph> {key: 1, link: self}, N<Graph>{key: bump<Graph>(), link: self}]`
to `P` (`let P .= Graph::nodes();`), `bump` pushing into `G::nodes()`; it
expects the growth rejected at `bump` (18:60). Language §3.9
(`docs/design/language/03.9-relative-references.md`) allows `self` in an
`in pool` field "when constructing directly within `pool` (`push`,
`append`, or element assignment)"; §4.2 builds an appended literal's
elements where they reside and lets nothing grow the array meanwhile.

With `link: N<G>&<u32 in G.nodes>`, `honki check` rejects `self` ("self
initializes ... only in a literal being built inside Graph.nodes") in
`Graph::nodes().append([N<Graph> { key: 1, link: self }]);` and in
`let P .= Graph::nodes(); P.push(N<Graph> { key: 1, link: self });` (the
case, at 18:39). `honki/check/instances.honk` (`self_in_pool`) takes only
the literal as the call's own argument, not an element of an appended
array literal, and only a receiver that is the member's call (`pool_at`),
not a `let` of it.

The growth itself is judged: `P.append([N<Graph> { key: bump<Graph>(),
link: Graph::nodes()[0] }]);` is rejected at `bump`. Fix: accept `self`
in an appended literal's elements and through a `let` reference to the
pool member's array, as `honki/check/growth.honk` (`var_owner`) already
treats such a `let`.
