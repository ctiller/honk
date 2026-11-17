# Reference expansion rejects named floating arithmetic

`honki/check/constfor.honk` recognizes literals and some integer arithmetic
as named constant initializers, but `named_const` has no recursive binary
expression case. Thus `let H = 1.5 * 2.0; const for <C> in [H] { ... }`
is rejected despite `docs/design/language/03.1-scalars.md` §3.1 and
`docs/design/language/06.5-for.md` §6.5.

The reference rejects `tests/typing/const_for_float_arithmetic.honk` and
`tests/typing/const_for_float_nonfinite.honk`; the latter reports
18:23, "const for source requires a scalar or string constant". Both
compilers now execute these cases with their reviewed oracles.

Recognize binary expressions of named constant operands in global
initializers. Preserve the separate restriction on direct floating
arithmetic in a `const for` source list, covered by
`tests/errors_tc/const_for_float_computation.honk`.
