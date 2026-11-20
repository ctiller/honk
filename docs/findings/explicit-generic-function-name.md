# Explicit function arguments reject generic functions

`docs/design/language/07.6-static-function-values.md` permits function
names as explicit arguments and passes the whole overload set.
`honki/check/funval.honk` (`fn_type_arg`) excludes generic functions.

An invented program declared `fn identity<T>(x: T) -> T { x }` and
`fn take<{F}>(x: i64) -> i64 { F(x) }`. Honki running
`print(f"{take<identity>(31)}")` exited 2 with "unknown type: identity".
Changing only that call to `take(31, identity)` printed 31 and exited 0.

Bind the same overload set in explicit and ordinary argument positions,
including a generic function, and instantiate it at each call of `F`.
