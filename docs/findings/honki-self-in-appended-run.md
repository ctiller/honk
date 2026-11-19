# honki rejects `self` in a run appended to a pool, or pushed through a let naming it

`docs/design/language/03.9-relative-references.md`: in `in pool` fields
`self` is "valid only when constructing directly within `pool` (`push`,
`append`, or element assignment)". `honki/check/instances.honk`
(`self_in_pool`) takes only a literal that is itself a push's argument
on the pool member's call: it rejects `self` in an element of an array
literal appended to the pool, and in a literal pushed or appended
through `let P .= Graph::nodes();`.

Evidence: `tests/errors_tc/construct_grow_append_relative.honk` stops at
18:39 ("self initializes N<Graph>&<u32 in Graph.nodes> only in a literal
being built inside Graph.nodes ...") before the growth error it expects
at 18:60.

Accepting those forms, with the pool's growth judged through its member
in a callee, passes the case but also accepts
`P.append([N<Graph> { key: 1, link: self }, N<Graph> { key: { P.push(N<Graph> { key: 9, link: self }); 2 }, link: self }]);`,
a growth written in the argument itself, which §1.3(4) rejects and
honki does not judge (`case-pool-growth-under-construction.md`). Fix:
judge that growth first, then accept the forms.
