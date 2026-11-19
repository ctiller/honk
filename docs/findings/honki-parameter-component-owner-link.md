# honki does not judge a link from a `let` bound into a parameter's component

`honki/check/compown.honk` says a `let` reference bound to a component
of a parameter's storage records that owner, "so a link it gives is
judged as the owner's component". With `import slot_pool;`, `struct
Node { id: i64, me: Node&<u32>, next: Node&<u32>? }`, `fn linked(first:
Node&, id: i64) -> Node { Node { id: id, me: self, next: first } }` on
lines 1 to 3 and

```honk
fn g(p: slot_pool<Node>&) {
    var q = slot_pool<Node> {};
    let first .= p.alloc_with() { Node { id: 1, me: self } };
    q.items.push(linked(first, 2));
}
```

`honki check` reports `honki does not define this yet` at 7:18;
`honkc` rejects there (§3.9, `docs/design/language/03.9-relative-references.md`).
Without `q`, `p.items.push(linked(first, 2))` (valid; `honkc` accepts)
stops at 6:18 the same way. Locals as owners are judged.

Fix: judge it, or narrow the comment to locals; a reject and an
accepted case of this shape.
