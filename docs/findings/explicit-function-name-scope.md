# Explicit function arguments ignore qualification and value shadowing

`docs/design/language/07.6-static-function-values.md` says explicit function
names resolve where written under
`docs/design/language/11.1-modules-and-globals.md`.
`honki/check/funval.honk` (`fn_type_arg`) instead looks up functions without
preserving global qualification or checking a shadowing value.

An invented program defined global `answer() -> i64 { 19 }`,
`call<{F}>() -> i64 { F() }`, and a nested `answer() -> i64 { 23 }`.
Inside the nested scope, `call<answer>() + call<::answer>()` printed 46 in
honki (exit 0); lexical lookup requires 42. Another program declared
`let answer = 23;` before `call<answer>()`; honki printed the global
function's 19 (exit 0), although the innermost declaration is not a function.
Changing only the explicit generic arguments to ordinary function arguments
made honki print 42 and reject the shadowing case, respectively.

`tests/typing/explicit_funval_qualified_shadow_ok.honk` and
`tests/errors_tc/explicit_funval_value_shadow_reject.honk` retain these
counterexamples. Resolve the qualified name and ordinary lexical scope
before binding its overload set.
