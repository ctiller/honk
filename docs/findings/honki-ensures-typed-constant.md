# `ensures` naming an annotated constant global is not evaluated

`docs/design/language/07.3-returns-and-placement.md` §7.3: a member whose
`ensures X` evaluates to `false` at compile time does not resume;
`docs/design/language/03.1-scalars.md` §3.1 makes every global `let` with a
compile-time initializer a named constant, annotated or not. With
`let K: i64 = 1;` and `effect stop(code: i64) -> i64 ensures K == 2;`,
`fn go() -> i64 / { Stop } { Stop::stop(1); }` is rejected by `honki`
("function go can fall off the end"); with `let K = 1;` it is accepted.
`honki/check/completion.honk`'s `const_bool` admits only operands
`int_shape` accepts, which excludes annotated globals.

Fix: evaluate the clause's operands as `const_int` does any named constant
(see `docs/findings/honki-ensures-constant-function-call.md` for calls).
