# honki does not judge a link to a component in a function's value result

`docs/design/language/09.2-roots-and-depth-check.md`: a reference result
is rooted in what its arguments name. `honkc` accepts:

```honk
import slot_pool;
struct Node { depth: i64, left: Node&<u32>?, right: Node&<u32>? }
fn leaf(p: slot_pool<Node>&) -> Node& { return p.items.push(Node { 1, null, null }); }
fn mk(p: slot_pool<Node>&) -> Node {
    let l .= leaf(p);
    Node { 2, l, null }
}
```

`honki check` reports `honki does not define this yet` at 6:15 (`l`),
and the same with line 5 `let l .= p.items.push(Node { 1, null, null });`.
`honki/check/relresult.honk` does not judge the link in `mk`'s result.

Fix: judge it as the parameter's component, with an accepted case of
this shape.
