# honki resolves a block parameter's size expression naming a local or parameter to a global

`honki/check/funval.honk` (`block_sizes_ok`) rejects a block parameter's
array size only when it is a bare name: with `let K = 3;` global and
`var K = 5;` in main, `apply([1, 2, 3]) { v: i64[K + 0] => v.len }` runs
and prints 3 (the global K), and `both(5) { K: i64, v: i64[K + 0] => v.len + K }`
prints 8. honk0 and honkc reject them ("array size K names a local
variable, not a constant", "... names a parameter, not a constant"), and
honki rejects `fn g(K: i64, v: i64[K + 0])` the same way, as
`docs/design/language/03.3-the-array-family.md` §3.3 asks of a signature.
`tests/errors_tc/const_name_block_param_type.honk` and
`tests/errors_tc/const_name_block_param_param.honk` cover only the bare name.

Fix: judge every name in a block parameter's size expression as a
function signature's are; add reject cases with a compound size.
