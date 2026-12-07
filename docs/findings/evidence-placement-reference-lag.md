# `honki` and acceptance cases predate statement evidence

`docs/design/04.8-evidence-scope.md` and
`docs/design/language/14.1-statements-and-expressions.md` put statement
evidence after the `;`, reserve `by`, add the `⚠️`/`🎲` marks, and drop
block proofs and `return by`. `honki/syntax/parse_stmt.honk` and
`honki/syntax/parse_expr.honk` still parse the earlier forms, and `honki`
names AST fields `by` (`honki/check/`, `honki/run/`).

About 527 cases under `tests/` write `assert P by ...;`, 7 write
`invariant`/`decreases P by ...`, and `tests/proofs/by_block_bare_return_ok.honk`,
`tests/proofs/by_call_return_ok.honk`, and `tests/errors/type_named_by.honk`
test `return by` or `by` as a name. Block evidence such as
`{ x++; } by runtime_check();` is now a compile error.

Update `honki` to §4.8 and §14.1, then migrate the cases, with acceptance
cases for each new form and rejection.
