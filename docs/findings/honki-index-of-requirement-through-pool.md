# honki cannot pass an `index_of` requirement through a capability's pool

`tests/stdlib/stdlib_slot_pool_named_free.honk` frees nodes through
`fn release<G: Nodes>(p: slot_pool<Node<G>>&, n: Node<G>&) { p.free_ref(n); }`,
`free_ref` being `pool.items.index_of(value)` (`stdlib/slot_pool.honk`).
`destroy<G>` calls `release<G>(G::pool(), n)` with its own parameter `n`;
its callers pass `n.next` (a link `in G.items`) and `make<Nodes>(3)`'s
result (from `G::pool().alloc_with()`).

`honki check` rejects the call at 24:5: ".index_of needs a reference rooted
at the array itself (§3.3); this one is n, which release takes as a
parameter, from any root". `honki/check/indexing.honk` (`exact_root`,
`add_requirement`) passes the requirement to callers only when both the
array and the reference come from the caller's parameters; here the array
is a pool member's handler state (`G::pool().items`), so it judges `n`
as rooted nowhere.

Language §3.3 (`docs/design/language/03.3-the-array-family.md`) requires
`r` "rooted at the array *exactly*"; effects §3.7
(`docs/design/03.7-capability-instances.md`) makes `G.items` the one
array the handler's `items` member returns, here `pool.items`, and §3.9
roots a loaded `in pool` link exactly at that pool.

Fix: record such a requirement against the pool (as `pool_at` codes it in
`honki/check/instances.honk`) and judge each caller's argument there: a
link `in G.items` or a reference from `G::pool()`'s slots. Open: whether
§3.7 identifies `G::pool().items` with `G.items` without reading the
handler's bodies.
