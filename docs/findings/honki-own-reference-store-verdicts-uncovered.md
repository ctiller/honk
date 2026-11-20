# Own-reference store verdicts honki gives that no case pins

`own_mask` (`honki/check/ownstore.honk`) and `outlives_store`
(`honki/check/storesum.honk`) judge a call by the storage a reference
argument names where the callee stores that reference parameter itself
(by `.=`, as `&` of it, or as a literal's field declared a reference or
optional), but not a call whose callee may reach its caller
(`cycle_judges`, by call names: `docs/findings/honki-own-store-cycle-by-name.md`)
where the store is one the cycle store rule judges, left to that rule
(§7.8); a narrowed optional argument is judged at what it names. Language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`: Store;
parameters inherit roots from each call site) settles each rejection
this gives; only `tests/errors_tc/cycle_read_through_local.honk` pins
one. With `struct Node { v: i64, left: Node? }`, `struct K { r: Node? }`
and `var mine = Node { v: 7, left: o };` local to the caller, honki
rejects `rest(c, mine)`, where main's honki accepts, when
`rest(c: K[>..]&, l: Node&)` does `c.push(K { r: l });`,
`c.push(K { r: &l });`, `c[0].r .= l;` or `c[0] = K { r: l };` (also
called in a `for` loop, and with `rest` generic over another
parameter), when `rest(c: E[>..]&, l: Node&)` does
`c.push(E.A { r: l });` with `enum E { A { r: Node? } }`, and when
`c: Ctx&` with `struct Ctx { nodes: append Node[>..]& }` does
`c.nodes.push(Node { v: 0, left: l });`. Each needs a reject case
under `tests/errors_tc/`.
