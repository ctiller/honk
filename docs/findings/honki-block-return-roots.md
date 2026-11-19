# honki judges a block's lexical return of a reference without the call it leaves

Language §7.6 (`docs/design/language/07.6-static-function-values.md`,
lexical return) and §9.2 Return: a `return` in a block leaves the
function the block is written in, and the call of the function the block
was handed to. `honki check` on these `tests/errors_tc/` cases:

* `funval_return_callee_local`: "returning a reference into a temporary"
  at 16:33; expects 16:26 "returning a reference rooted in local, which
  dies with the call of apply that this return leaves".
* `funval_return_block_local`: "rooted in loc, which dies with this
  function" at 16:50; expects 16:43 and the same "call of apply" wording.
* `funval_return_target_local`: accepted; `x` is rooted, through
  `each_elem`'s `F(&xs[i])`, at the caller's `loc`.

The lexical-return path in `honki/check/stmt.honk` checks the value with
`want_ref` (`honki/check/call.honk`), which reports at the value with the
function's own wording.

Fix: at a block's lexical return, root a block parameter at what the
`F(...)` call gives it, mapped through that function's call, and report
at the `return`, naming the call it leaves when the root is a local of
the block or of that callee.
