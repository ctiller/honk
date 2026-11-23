# `07.2-diagnostics.md` cites `if`/`match` as a function-value argument

`docs/design/07.2-diagnostics.md` (lines 26–28) illustrates branch-leaf
diagnostic reporting with "(a function-value argument one branch gives that is
not a function)".

Under `docs/design/language/07.6-static-function-values.md` (§7.6),
function-value parameters (`<{F}>`) are bound only by explicit generic arguments
(`tyargs`, which syntactically accept types/names, not `if`/`match`) or by a
trailing block literal (`{ ... }`), never by positional value arguments. An `if`
or `match` expression can therefore never occupy a function-value argument
position (see also `tests/errors_tc/fnval_if_argument.honk` and
`tests/errors_tc/fnval_match_argument.honk`, tracked in
`docs/findings/honki-ufcs-function-value-receiver-position.md`).

Fix: remove or replace the stale parenthetical in
`docs/design/07.2-diagnostics.md` when updating the `fnval_*` rejection cases.
