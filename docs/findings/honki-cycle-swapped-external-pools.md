# honki rejects a cycle's store from external pools a back edge swaps

`docs/design/language/07.8-recursion.md` (external pools): resizable
arrays passed by reference from outside the cycle are exempt from the
cycle store rule, and a recursive call passing another such pool calls
another specialization. `honki/check/cyclestore.honk`
(`check_cycle_stores`) breaks a forwarded class holding two parameters
of one function, so with main's `a`, `b: Node[>..]` and `k: Keep`
(`struct Keep { last: Node&? }`) honki rejects at the stored value, 5:15 with `import std;`, `Node` and `Keep` declared first ("references may
only be passed down, not stored, inside a recursive cycle"):

```honk
fn expr(xs: append Node[>..]&, ys: append Node[>..]&, k: Keep&, d: i64) -> i64 {
    k.last .= xs.push(Node { v: d, left: null, right: null });
    if d < 4 { return expr(ys, xs, k, d + 1); }
    return 0;
}
```

`k.last .= xs[0];` there is rejected the same way; the push form became
so when the cycle store rule began reading a push's result as rooted at
its array. Passing `expr(xs, ys, ...)` is accepted. `honkc` accepts all.

Fix: let a parameter given only parameters rooted outside every cycle
stay rooted outside (the external-pool exemption), keeping the class
rule for forwarding; an ok case of the swap as its artifact.
