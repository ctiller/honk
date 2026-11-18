# honki loses the root of a reference result taken from a root struct's component

`docs/design/language/09.2-roots-and-depth-check.md`: a reference result
is rooted in what its arguments name. With `import slot_pool;` and
`struct Node { depth: i64, left: Node&<u32>?, right: Node&<u32>? }`,

```honk
fn leaf(p: slot_pool<Node>&) -> Node& { return p.items.push(Node { 1, null, null }); }
fn mk(p: slot_pool<Node>&) -> Node {
    let l .= leaf(p);
    Node { 2, l, null }
}
```

`honki` (`honki/check/roots.honk`, `root` of a call) gives `l` no root: the
result is rooted at `p`'s component `items`, which the call's summary does
not carry to the argument. So the link `l` in `mk`'s result is not judged
(`honki does not define this yet`), and
`tests/optimizer/basecase_captures.honk` (`build`, line 43) fails the same
way. With `p: Node[>..]&` and `p.push(...)` the root is found.

Fix: root a reference result at the argument whose component the callee's
result names.
