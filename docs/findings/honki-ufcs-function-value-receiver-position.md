# Where a method call's function-name receiver goes among a call's arguments

`docs/design/language/07.1-declarations-and-generics.md` (§7.1): `x.f(a)`
is `f(x, a)`. `docs/design/language/07.6-static-function-values.md` (§7.6)
says what a function-value argument may be but not where it goes among a
call's positional arguments.

Evidence: with `fn hi(x: i64)` and `fn apply2<{F}>(x: i64) { F(x); }`,
`honki run` accepts `apply2(4, hi)` (printing `hi 4`) and rejects both
`apply2(hi, 4)` and `hi.apply2(4)` at `hi` with "unknown variable: hi":
`honki/check/call.honk` binds function-value arguments after the value
arguments. `relay.apply()` (no value arguments) runs, as
`tests/errors_tc/optional_recursive_value_chain.honk` needs.

Options: (a) function-value arguments follow the value arguments, so
`hi.apply2(4)` is an error and §7.1 says a function-name receiver works
only without other arguments; (b) a function-name receiver binds the
first function-value parameter wherever it is; (c) arguments bind in
the order the generic parameters and value parameters are written.
Each needs an acceptance case once chosen.
