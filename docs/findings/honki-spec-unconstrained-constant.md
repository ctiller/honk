# Whether an array literal's constants in spec code are int

`docs/design/04.6-spec-types.md` says "an unconstrained [integer constant]
is `int`". `honki/check/expr.honk` (`check`, `IntLit`) gives one `int` in
spec code, except an element of an array literal checked with no element
type wanted, which keeps `i64`.

Making such elements `int` too would make `[1, 2, 3, 4, 5, 6, 7, 8]` in
`assert xs == [1, 2, 3, 4, 5, 6, 7, 8]` (`xs: i64[8]`,
`tests/stdlib/stdlib_std.honk:132`) an `int[8]`, a type `==` rejects
against `i64[8]`. §4.6 does not say whether an array literal's elements
are unconstrained there or adapt to the other operand's element type, as
language §6.1's constants do.

Fix: state in §4.6 that a constant inside a literal compared with or
assigned to a typed value adapts to that type (then honki's choice
stands), or that it is `int` (then `==` must convert the array).
