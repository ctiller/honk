# `apply(3, size)` in tests/typing/explicit_type_args.honk

```honk
fn size<T>() -> i64 { ... }
// A named function value called with an explicit list.
fn apply<{F}>(n: i64) -> i64 { F<u16>() * n }
print(f"{apply(3, size)}");   // the test expects 6
```

What the text says: `docs/design/language/07.6-static-function-values.md`
(§7.6): "Function-value parameters are bound only by explicit generic
arguments or by a trailing block literal", and "A function-value
parameter is never bound as a positional value argument (`foo(1, h)`,
`foo(h, 1)`) ... passing a function name in either position is a compile
error."

`tests/typing/explicit_type_args.honk` (spec §7.7, `expect: "ok"`) binds
`apply`'s `F` by passing `size` as a second positional argument, and its
last expected line, `6`, is that call's value. Under §7.6 the call is a
compile error, and `apply<size>(3)` is the form that binds `F`. The
case the test is about, type arguments written on the call `F<u16>()`, is
the same in either form.

Question: should the test bind `F` with `apply<size>(3)` (§7.6 as
written), or does §7.6 allow a function name as a positional argument
for a function-value parameter after all?
