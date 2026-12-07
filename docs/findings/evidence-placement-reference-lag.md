# `honki` and acceptance cases predate statement evidence

`docs/design/04.8-evidence-scope.md` and
`docs/design/language/14.1-statements-and-expressions.md` put statement
evidence after the `;`, reserve `by`, add the `⚠️`/`🎲` marks and
`discharge p;`, make a `by` on a block or covering nothing an error, and drop
block proofs and `return by`. `honki/syntax/parse_stmt.honk` and
`honki/syntax/parse_expr.honk` parse the earlier forms, and `honki` names AST
fields `by` (`honki/check/`, `honki/run/`).

Cases needing migration include about 527 under `tests/` writing
`assert P by ...;`, 5 with loop `invariant`/`decreases P by ...`, block proofs
(`tests/proofs/spec_field_in_spec_code_ok.honk`), `return by`
(`tests/proofs/by_block_bare_return_ok.honk`), function evidence with no
`ensures`, and about 20 using `by` as a name (e.g.
`tests/errors/type_named_by.honk`, `tests/proofs/by_call_return_ok.honk`,
`tests/proofs/abortfree_by_name_ok.honk`, `tests/typing/param_defaults.honk`).

Update `honki` to §4.8 and §14.1, then migrate the cases, adding acceptance
cases for each new form and rejection.
