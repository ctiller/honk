# honki resolves a positional function argument past a captured value

In `honki/check/funval.honk`, `fn_binding` handles extra positional
arguments for `{F}` function-value parameters
(`fn call2<{F}>(x: i64) -> i64 { F() + x }; call2(0, answer)`). It checks
only `lookup` in the current function's locals and does not check captured
value bindings from enclosing functions.

Inside a nested function whose enclosing function declares
`let answer = 5;`, `call2(0, answer)` resolves to top-level `fn answer()`
in `honki`, whereas `honk0` and `honkc` reject it with `too many arguments`
because `answer` is shadowed by a value binding. (The explicit `<answer>`
form is rejected by `shadowing_value` / `captured_shadow`.)

Fix: check `captured_shadow` in `fn_binding` as well (or align the
diagnostic with `honk0`/`honkc` and add a reject case for the positional
form).
