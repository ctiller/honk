# `ensures` of a compile-time-evaluatable call is not constant false

`docs/design/language/07.3-returns-and-placement.md` §7.3: a member whose
`ensures X` evaluates to `false` under §3.1's compile-time rules does not
resume, and `docs/design/language/03.1-scalars.md` §3.1 counts "a
compile-time-evaluatable function call". With `fn no() -> bool { false }`
and `effect stop(code: i64) -> i64 ensures no();`,
`fn go() -> i64 / { Stop } { Stop::stop(1); }` is rejected by `honki`
("function go can fall off the end"), on main and the change; `ensures
false` and `ensures 1 == 2` are accepted (`honki/check/completion.honk`).

Fix: evaluate `ensures` with the compile-time evaluator, calls included.
