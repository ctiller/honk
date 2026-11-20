# honki accepts a relative link read before a loop rebinds its reference

`docs/design/language/09.2-roots-and-depth-check.md` (rebinding and loops):
a read before a rebinding in a loop observes both roots. honki judges a
link made directly from a `var` reference again at the loop's end
(`honki/check/loopnull.honk`, `var_link_rejudge`), but still accepts two
forms, with `xs`, `ys` of type `Node[>..]` in `main`:

```honk
struct Node { id: i64, next: Node&<u32>? }
fn make(first: Node&, id: i64) -> Node { Node { id: id, next: first } }
// in main:
var r .= xs[0];
for i in 2 { xs.push(make(r, 2)); r .= ys[0]; }
var n: Node& = xs[0];
for i in 3 {
    if i == 1 { n .= ys[0]; continue; }
    xs[0].next .= n;
}
```

The link in `make`'s result is judged through the call
(`honki/check/relresult.honk`, `several_roots` sees no second root), not
again at the loop's end. In the second loop the rebinding reaches the
read only through the `continue`, and the root the body leaves at its
end, which `var_link_rejudge` compares, is `xs` alone. The direct form
(`xs.push(Node { id: 2, next: r }); r .= ys[0];`) is rejected.

Also accepted: `n .= m; xs[0].next .= n; m .= ys[0];` with `var m: Node&
= xs[1];` before the loop, where the pass's rebinding of `n` takes `m`'s
root, which is `ys` from the second pass on (`var_link_rejudge` skips a
link every path to which rebinds `n`, whatever the rebinding names); and
any of these loops calling a nested function, function value, block
literal or capability member, or holding a `with`, which
`var_link_rejudge` leaves unjudged, so a rebinding made there to `ys`
after the link is accepted.

Fix: judge a link from a call's result in a loop body under the roots
later iterations give the reference, take the roots a `continue`
carries to the loop's head and those of the value a pass rebinds the
reference to into the comparison, and follow the rebindings of called
code; add a reject case for each form.
