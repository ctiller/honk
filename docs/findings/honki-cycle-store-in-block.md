# honki misses a recursive cycle's store written in a block argument

Language §7.8 (`docs/design/language/07.8-recursion.md`, cycle store
rule: a reference rooted at a local of a function in the cycle may never
be stored) and §7.6 (a block runs in the call that calls it). With
`struct Cell { v: i64, link: Cell&? }` and
`fn twice<{F}>() { F(0); F(1); }`, `honki check` accepts:

```honk
fn f(p: Cell&, q: Cell&, n: i64) -> i64 {
    twice() { i => q.link .= p; };
    if n > 0 { var local = Cell { v: 5, link: null }; return f(local, q, n - 1); }
    return 0;
}
```

called as `f(a, b, 2)`, though the second activation stores a
reference to the first's `local` into `b`. Written directly in `f`,
`q.link .= p;` is rejected ("references may only be passed down, not
stored, inside a recursive cycle"). `honki/check/cyclestore.honk`
(`cycle_stores`) does not look into `FunVal` nodes, though its header
says a block in a cycle names its home's parameters as the home does.

The program needs a reject case under `tests/errors_tc/`.
