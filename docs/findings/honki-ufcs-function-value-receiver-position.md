# Reject positional and UFCS function-value arguments across implementations and tests

`docs/design/language/07.6-static-function-values.md` (§7.6) and
`docs/design/language/07.1-declarations-and-generics.md` (§7.1) specify that
function-value parameters (`<{F}>`) are bound only by explicit generic
arguments (`foo<h>(1)`) or a trailing block literal (`foo(1) { x => ... }`),
never as a positional value argument (`foo(1, h)`, `foo(h, 1)`) or as a UFCS
receiver (`h.foo(1)`, `h.apply()`).

Evidence: with `fn hi(x: i64)` and `fn apply2<{F}>(x: i64) { F(x); }`,
both `honk0` and `honki` currently accept positional named-function arguments
(`apply2(4, hi)`) and zero-value-argument UFCS function-name receivers
(`relay.apply()`, used in `tests/errors_tc/optional_recursive_value_chain.honk`);
roughly 95 existing test files under `tests/` (for example
`tests/coverage/tcf_fn_value_param_ok.honk` and
`tests/codegen/named_fn_value_scope.honk`) also pass named functions
positionally.

Next steps:
1. Migrate existing tests that pass named functions positionally or via UFCS
   to explicit generic arguments (`foo<h>(1)`, `apply<relay>()`) or trailing
   block literals.
2. Update `honk0`, `honki`, and `honkc` so function-value parameters are bound
   only via explicit generic arguments or trailing block literals, rejecting
   positional function-value arguments and UFCS function-name receivers.
3. Add rejection acceptance cases for `apply2(4, hi)`, `apply2(hi, 4)`,
   `hi.apply2(4)`, and `relay.apply()`.
