# An unconstrained integer constant in spec code is not an int

`docs/design/04.6-spec-types.md` says "an unconstrained [integer constant]
is `int`". `honki/check/expr.honk` (`check`, `IntLit`) still gives a lone
constant with no type wanted `i64` (`u64` past `i64.max`) in spec code;
only a tree of constants that is an operand of an arithmetic operator
(`honki/check/specnum.honk`) becomes `int`.

Making every such constant `int` would make the elements of an array
literal compared with a machine array (`assert xs == [1, 2, 3]` for
`xs: i64[3]`, as `tests/stdlib/stdlib_std.honk` writes) `int`, a type
`==` then rejects against `i64[3]`. §4.6 does not say whether an array
literal's elements are unconstrained there or adapt to the other operand's
element type, as language §6.1's constants do.

Fix: state in §4.6 that a constant inside a literal compared with or
assigned to a typed value adapts to that type, then make honki give every
other unconstrained constant in spec code `int`.
