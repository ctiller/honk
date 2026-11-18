# Cases disagree on the variable-mode diagnostic's wording

`tests/coverage/syn_const_for_varmode_scalar.honk` expects "variable mode
requires an ADT type", while `tests/coverage/eff_alias_varmode_reject.honk`
and `tests/coverage/tcf_generic_varmode_non_adt.honk` expect "variable mode
(..) requires an ADT type" (the latter ", not i64"). No message contains
both, so `honki/check/decls.honk`, which says "variable mode (..) requires
an ADT type, not i64" at the case's position, fails the first.
`docs/design/language/03.5-algebraic-data-types.md` words no diagnostic.

Fix: change the first case's `message` to "variable mode (..) requires an
ADT type" (its position already agrees).
