# honki takes no built-in function's name as a function value

`docs/design/language/07.6-static-function-values.md` (§7.6): "An argument
to a function-value parameter must be a function name or an in-place block
literal", and `docs/design/language/12-builtins-and-stdlib.md` defines
built-in functions. `tests/runtime/trim_memory_paths.honk` (line 62)
passes `trim_memory` to `apply`.

`honki check` reports "a function value must be a function name or block
literal" at 62:18: `honki/check/funval.honk` (`fn_binding`) looks only at
declared functions.

Fixing that alone does not pass the case: binding `trim_memory` (a third
binding kind, its call checked as the builtin's) was observed on a branch
build to check the case and print its oracle with `honki run --fuel
200000000`, but to run out of fuel at 120000000. The case has no
`timeout`, so the suite gives it "short"'s 20000000
(`honki/driver/suite.honk`, `fuel_of`): its 2 MB arrays are walked byte
by byte. The case needs `timeout: "long"` (testing.md) before the fix can
land with it as its revert artifact.

Fix: give the case that timeout; then bind a built-in of fixed signature
as a function value; one whose signature is generic or special may stay
"does not define this yet".
