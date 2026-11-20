# Captured block-local generic enum defaults do not see earlier type parameters

`docs/design/language/07.1-declarations-and-generics.md` permits a default type
argument to name earlier parameters. `honki/check/localtypes.honk` (`captured_enum`,
line 316) still calls `default_targ(g, a, src, gp)` instead of
`default_targ_env(g, a, src, gens, first, k)`:

```honk
fn wrap<W>(w: W) -> i64 {
    enum Pair<T, U = T> { A { v: T }, B { v: U, w: W } }
    let x: Pair<i64> = Pair<i64>.B { v: 42, w: w };
    match x { A a => { return a.v; }, B b => { return b.v; } }
}
```

`honki check` rejects this at `3:22` with `unknown type: T`.

Fix: call `default_targ_env(g, a, src, gens, first, k)` in `captured_enum`
(`honki/check/localtypes.honk`), matching `captured_type`.
