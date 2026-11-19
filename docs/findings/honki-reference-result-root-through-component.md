# honki misjudges a recursive call's result root when its base case calls a function

`docs/design/language/09.2-roots-and-depth-check.md`: a reference result
is rooted in what its arguments name. `honkc` accepts:

```honk
import slot_pool;
struct Node { depth: i64, left: Node&<u32>?, right: Node&<u32>? }
fn leafg<T, {F}>(p: slot_pool<T>&) -> T& { return p.items.push(F()); }
fn build(p: slot_pool<Node>&, depth: i64) -> Node& {
    if depth == 1 { return leafg(p) { Node { 1, null, null } }; }
    let l .= build(p, depth - 1);
    return p.items.push(Node { depth, l, null });
}
program main(args: const u8[:][:]) / {} { var pool = slot_pool<Node> {}; let n .= build(pool, 3); }
```

`honki check` reports the link `l` as `honki does not define this yet`
at 7:39. With line 3 a non-generic `fn leafn(p: slot_pool<Node>&) ->
Node& { return p.items.push(Node { 1, null, null }); }` and line 5
`return leafn(p);`, it rejects at 7:39 ("this reference is rooted at
p"), which `honkc` accepts. With `p.items.push(...)` in the base case it
accepts. In a debugging build of the generic shape, the read of
`build`'s own summary (`honki/check/retroots.honk`, `rs_terms_for`)
while it is checked found no terms from the generic call's return, and
the failure then stands (`check_settled` skips the failing body).
`tests/optimizer/basecase_captures.honk` (`build`, line 43, whose base
case calls `p.alloc_with()`) is undefined the same way.

Fix: root `l` at `p`'s component as the base case's callee gives it,
both while `build`'s own summary is incomplete and through a call.
