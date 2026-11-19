# honki roots a call result at only two branches of a nested conditional argument

With `fn same(v: i64&) -> i64& { v }`, `r .= same(if c { b } else if a > 5
{ a } else { d });`, where `d` is in an inner block that `r` outlives, is
accepted, and with `a = -1` `honki run` prints 3 after `d`'s block ends.
The two-branch form is rejected
(`tests/errors_tc/branch_reference_result_scope.honk`). Language §4.1 and
§9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) root the result
at every branch.

Fix: root the call result at every branch of a nested conditional
(`branch_lent` / `branch_owners` in `honki/check/retroots.honk` and
`roots.honk`); add the program as a reject case.
