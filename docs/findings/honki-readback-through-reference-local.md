# honki misses a read-back through a reference local bound to a holder's element

`var hs = [Holder { node: n }, Holder { node: m }]; let h: Holder& = hs[0];
let r: Node& = h.node; r.p .= x;`, with `n` outer and `x` inner, is
accepted, and `honki run` prints 5 after `x`'s block. `var h = hs[0]` and
`let r: Node& = hs[0].node` in the same position are rejected. Language
§9.5 read-back rule 2 (`docs/design/language/09.5-writability.md`) and §9.2
Store reject it.

Fix: give a reference local bound to a holder's element the holder's
outermost record, as `read_from_holder` in `honki/check/lend.honk` does for
a copy; add a reject case.
