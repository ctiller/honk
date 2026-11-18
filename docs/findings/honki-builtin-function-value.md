# honki takes no built-in function's name as a function value

`docs/design/language/07.6-static-function-values.md` (§7.6): "An argument
to a function-value parameter must be a function name or an in-place block
literal", and `docs/design/language/12-builtins-and-stdlib.md` defines
built-in functions. `tests/runtime/trim_memory_paths.honk` (line 62)
passes `trim_memory` to `apply`.

`honki check` reports "a function value must be a function name or block
literal" at 62:18: `honki/check/funval.honk` (`fn_binding`) looks only at
declared functions.

Fix: bind a built-in of fixed signature as a function value; one whose
signature is generic or special may stay "does not define this yet".
