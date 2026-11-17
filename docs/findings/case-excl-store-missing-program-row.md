# Exclusive-store rejection omits the program row

`tests/errors_tc/excl_param_store_without_lifetime_reject.honk` expects a
typecheck rejection at its assignment on line 14, but its `program main`
on line 17 has no effect row. `docs/design/language/14-grammar.md` requires
`/ { ... }` in every `programdecl`, including an empty row.

`honki check` rejects this source at 17:36 with “a program writes its effect
row after `/`”, before judging the intended escape. Add `/ {}` to the
program declaration while retaining the assignment's rejection oracle.
