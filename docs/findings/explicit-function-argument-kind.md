# A function-value parameter accepts an explicit type argument it never calls

`docs/design/language/07.1-declarations-and-generics.md` binds each
explicit generic argument as a type or function name according to its
parameter, and `docs/design/language/07.6-static-function-values.md` makes
passing a non-function to a function-value parameter a compile-time error.
`honki/check/generic.honk` (`infer_call`) now resolves an explicit argument
to a type parameter as a type, and rejects a function name there
(`tests/errors_tc/explicit_function_in_type_slot_reject.honk`). The
opposite direction is still judged only where the callee calls `F`.

An invented program declared `fn call<{F}>() -> i64 { 0 }` and printed
`call<i64>()`: honki accepts it and prints 0 (exit 0). With the body
`{ F() }` honki rejects it at the callee, 3:25, "type parameter F is bound
to the type i64, not a function".

Fix: reject a type argument to a braced parameter at the argument. No
acceptance case pins this; a reject case with `F` unused is needed first.
