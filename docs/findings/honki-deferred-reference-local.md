# honki does not define a reference declared without a value

Language §4.4 (`docs/design/language/04.4-assignability.md`): "Definite
assignment requires all variables to be assigned before read", and §7.5
(`docs/design/language/07.5-nested-functions.md`) says when a nested
function's call assigns a free variable. `var r: Cell&;` assigned later
by `r .= cells[0];` is such a variable.

Evidence: `tests/errors_tc/nested_fn_reused_unassigned.honk` expects
"variable r may be used before it is assigned" at the second call's read
(17:24); `honki check` stops at 16:5 with "honki does not define this
yet: a reference declared without a value" (`honki/check/stmt.honk`,
`check_var_names`). The same program with `var r: i64;` and `r = 3;` is
rejected at the read, as the case expects.

Fix: bind such a reference as deferred (its first `.=` assigns it, its
root that binding's), run it, and let `dflow.honk` judge its reads.
