# A captured value does not hide a function passed by name

`docs/design/language/07.5-nested-functions.md` lets a nested function read
the enclosing function's variables, and
`docs/design/language/11.1-modules-and-globals.md` resolves a name to its
innermost declaration, whatever its kind; passing a value to a
function-value parameter is an error
(`docs/design/language/07.6-static-function-values.md`).

With `fn answer() -> i64 { 19 }` and `fn call<{F}>() -> i64 { F() }`,
`fn outer() -> i64 { let answer = 5; fn inner() -> i64 { call<answer>() }
inner() + answer }` prints 24 from `outer()`: `inner` binds the global
function, not `outer`'s value. The ordinary argument form,
`call2(0, answer)` with `fn call2<{F}>(x: i64) -> i64 { F() }`, does the
same (24). main's honki and today's branch agree. `honki/check/funval.honk`
judges a hiding value by `lookup` (`shadowing_value`, `fn_binding`), which
sees the scopes of the function being checked, not the values a nested
function captures (`upvalue_find`).

Fix: count a captured variable of the name as hiding the function, in
both forms. A reject case with each form is needed first.
