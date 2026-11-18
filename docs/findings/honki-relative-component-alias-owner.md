# honki does not judge a link through a reference rooted at a component

A reference local bound into a root struct's component is rooted at that
component (`honki/check/roots.honk`, `owner`), which names the field but
not which owner it belongs to. `honki/check/relresult.honk` judges a link
into a component only when the link's path names the owner directly, so
with `root struct P { items: Node[>..] = [], n: i64 = 0 }`,

```honk
fn alloc_with<{F}>(pool: P&) -> Node& { return pool.items.push(F()); }
// var pool = P {};
// let first .= pool.items.push(Node { id: 1, me: self });
alloc_with(pool) { linked(first, 2) };
```

is `honki does not define this yet` at the block's call `linked(first, …)` (`tests/stdlib/stdlib_slot_pool_builder.honk` 38:39) (`honkc` accepts;
`main`'s honki rejects it). `tests/stdlib/stdlib_slot_pool_builder.honk`
(line 38) stops the same way. Fix: record the owner a component root is
taken from with the root (`Root`), so a reference local carries it.
