# honki's own-store check finds recursive cycles by call names

`honki/check/ownstore.honk` (`cycle_judges`) leaves a call to the cycle
store rule (language §7.8, `docs/design/language/07.8-recursion.md`)
when the callee's top function reaches the caller's through the calls
written in them, matched by name, method calls included. A builtin
call of the same name counts, so with `struct Node { v: i64, left: Node? }`,
`struct K { r: Node? }`,
`fn rest(c: K[>..]&, l: Node&) { c.push(K { r: l }); }` and

```honk
fn push(c: K[>..]&, n: i64) {
    {
        var mine = Node { v: n, left: null };
        rest(c, mine);
    }
}
```

called as `push(ks, 7)` with `main` reading `ks[0].r` back, `honki
check` accepts (`rest`'s `c.push` is taken for a call of `push`, though
no cycle exists) and `honki run` gets stuck, as with main's honki. With
the caller named `put`, honki rejects at 3:47 ("storing a reference
rooted at l ... rest is called with one rooted at mine"), as §9.2
settles.

Options: match calls by the function they resolve to, where the callee's
body is checked, and treat an unresolved one as reaching; or judge such
calls only after the cycles are known (`honki/check/cycles.honk`). The
program needs a reject case under `tests/errors_tc/`.
