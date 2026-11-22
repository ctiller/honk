# honki drops earlier `.=` roots after single-level `if` or two-arm `match`

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) and §5.1
(`docs/design/language/05.1-grow-only-arrays.md`) specify flow-insensitive
root union: a later `.=` joins the new root into the variable's root set
rather than replacing earlier roots. Under that rule, `r .= o[0];` after
`if c { r .= q[0]; }` leaves `r` rooted in `q` at a later `q.clear()`, and
must be rejected.

`honk0` rejects all four forms, and `honki` rejects after a nested `if` or
three-arm `match`, but `honki` still accepts after a single-level `if` or
two-arm `match` (`honki/check/roots.honk`, `join_roots`). Fix `honki` to keep
earlier roots across all `.=` rebindings and add reject cases under
`tests/errors_tc/`.
