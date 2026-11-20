# An unused function parameter accepts an explicit type

`docs/design/language/07.1-declarations-and-generics.md` binds explicit
arguments according to each parameter's kind; §7.6 rejects non-functions
passed to function-value parameters.

An invented program declared `fn take<{F}>() -> i64 { 31 }` and printed
`take<i64>()`. Honki accepted it and printed 31 (exit 0). Changing the
body to `F()` made honki reject the binding as a type, demonstrating that
use of the parameter masks the absent declaration-kind check.

`honki/check/generic.honk` (`infer_call`) falls back to resolving a type
without requiring a function binding for a function-value parameter.
Check the argument's kind even when the function body never uses it.
