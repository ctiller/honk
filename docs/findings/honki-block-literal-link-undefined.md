# honki does not judge a link set in a builder block's literal

With `import slot_pool;` and `struct Node { id: i64, me: Node&<u32>,
next: Node&<u32>? }` on lines 1 and 2, in `main` (from line 3):

```honk
var a = slot_pool<Node> {};
var b = slot_pool<Node> {};
let first .= b.alloc_with() { Node { id: 1, me: self } };
let second .= a.alloc_with() { Node { id: 2, me: self, next: first } };
```

The block's literal links into `b.items` from a slot of `a.items`,
which `docs/design/language/03.4-placement-rules.md` (§3.4) and
`docs/design/language/03.9-relative-references.md` (§3.9) forbid;
`honkc` rejects at 7:19 (the call). `honki check` reports `honki does
not define this yet` at 7:66 (`first`), and the same for the valid
`b.alloc_with() { Node { id: 2, me: self, next: first } }`, which
`honkc` accepts. A link set through a function (`linked(first, 2)`) is
judged (`honki/check/relresult.honk`); one written in the block's own
literal is not (`honki/check/relref.honk`, `rel_root`, location
unknown).

Fix: judge a block literal's link against where the block's result
lands, as a function's result is, with a reject and an accepted case.
