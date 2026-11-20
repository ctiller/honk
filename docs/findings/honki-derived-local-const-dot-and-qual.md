# Derived local constants exclude `.len`/`.cap` and qualified global constants

`docs/design/language/03.1-scalars.md` (§3.1) defines a named constant's
initializer to include `.len`/`.cap` of a constant array or slice and any named
constant (including qualified globals). `const_int_expr` in
`honki/check/consts.honk` returns `false` for `Dot` expressions and for
identifiers with `q.name.parts != 1`:

```honk
let ARR: i64[3] = [1, 2, 3];
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let N = ARR.len + 1;
    let a: i64[N] = [0; N];
}
```

`honki check` rejects `i64[N]` with `array size N names a local variable, not a
constant`.

Fix: handle constant `.len`/`.cap` `Dot` expressions and qualified global
constants in `const_int_expr` (`honki/check/consts.honk`).
