# A type parameter accepts an explicit function argument

`docs/design/language/07.1-declarations-and-generics.md` requires each
explicit generic argument to bind as a type or function name according to
its parameter. In `honki/check/generic.honk`, `infer_call` tries
`fn_type_arg` for every position without checking that parameter's kind.

An invented program defined `fn answer() -> i64 { 19 }` and
`fn call<T>() -> i64 { 0 }`, then printed `call<answer>()`.
Honki accepted it and printed 0 (exit 0), though `answer` is a function and
`T` is a type parameter. The opposite mismatch, `call<i64>()` for
`fn call<{F}>() -> i64 { F() }`, was rejected.

Check the declared generic parameter's kind before resolving its explicit
argument. `tests/errors_tc/explicit_function_in_type_slot_reject.honk`
keeps the type parameter unused so later use cannot hide the missing check.
