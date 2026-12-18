# `honki` and `tests/` lag value generic parameters, generic handlers and `lower(p<...>)`

Language §7.7 (`docs/design/language/07.7-generics-and-monomorphization.md`),
§3.3 (`docs/design/language/03.3-the-array-family.md`), §11.3
(`docs/design/language/11.3-programs.md`), and §14/§14.1
(`docs/design/language/14-grammar.md`) specify compile-time value generic
parameters (`int`, `nat`, `i8`–`i64`, `u8`–`u64`, `bool`, and flat copyable
structs/enums built recursively from them), `T[N]` / `T[..N]` array bounds with
bare-bound call inference, generic `handler` declarations, and generic
non-`main` `program` declarations (`p<...>.build(args...)`, `lower(p<...>)`).

honki builds instances of generic programs whose generic parameters are
types (`p<i64>.build(...)`, `honki/tests/programs/generic_build_ok.honk`).
`honki/syntax/`, `honki/check/`, and `honki/run/` do not yet parse, check, or
specialize value generic parameters (of a function or of a program:
`p<3>.build(1)` does not parse), generic handlers, or `lower(p<...>)`
(which does not parse), and `tests/` has no acceptance cases covering any
of these, generic programs included.
