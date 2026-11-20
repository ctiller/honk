# honki misses a block's lexical return of what the function it is handed passes it

Language §7.6 (`docs/design/language/07.6-static-function-values.md`,
lexical return) and §9.2 Return: a `return` in a block leaves the function
the block is written in, so a reference it returns must be rooted outside
that function. `honki check` accepts
`tests/errors_tc/funval_return_target_local.honk`: `x` is rooted, through
`each_elem`'s `F(&xs[i])`, at the caller's local `loc`; the lexical-return
path in `honki/check/funval.honk` (`block_return_value`) roots a block
parameter at the parameter itself.

Fix: root a block parameter at what the `F(...)` call gives it, mapped
through the call of that function in the block's home, and report at the
`return`.
