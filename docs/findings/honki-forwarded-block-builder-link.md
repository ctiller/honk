# honki rejects a link between two results of a forwarding builder

With `import slot_pool;`, `struct Node { id: i64, me: Node&<u32>, next:
Node&<u32>? }`, `fn linked(first: Node&, id: i64) -> Node { Node { id:
id, me: self, next: first } }` and

```honk
fn forward<{F}>(pool: slot_pool<Node>&) -> Node& { pool.alloc_with(F) }
// in main:
var pa = slot_pool<Node> {};
let first .= forward(pa) { Node { id: 1, me: self } };
let second .= forward(pa) { linked(first, 2) };
```

both results are in `pa.items`, so the link stays in its component
(`docs/design/language/03.9-relative-references.md`, §3.4). `honki check`
rejects it at the second `forward` call (8:19 with the declarations on
lines 1 to 4 and `main` from line 5): "a relative reference must point
within the same root as its location"; `honkc` accepts.
`tests/stdlib/stdlib_slot_pool_builder.honk` forwards only after
binding `first` through `pool.alloc_with()`.

Fix: accept it, with an accepted case of this shape. One place to look:
`call_terms` (`honki/check/retterms.honk`) reads a component a callee's
returns give as "the whole of what that argument gives".
