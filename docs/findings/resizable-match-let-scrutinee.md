# A by-reference binder of a resizable ADT in a `let`

`docs/design/language/08-adts-in-use.md` (§8.1): "Matching a resizable ADT
likewise provides by-value binding only, since whole assignment can replace
its variant (§4.4)." The sentence has no exception, but
`tests/storage/named_result_adt_tail.honk` (ok) matches `r.tail`, an `E..`
whose variant `Many { xs: T[>..] }` is resizable, with `Many &m`, where `r`
is a `let`. §4.4 (`docs/design/language/04.4-assignability.md`): "`let`
prevents whole-variable or whole-field reassignment", so nothing can
replace that variant while `m` lives.

honk0's `flow_match.rs` and honkc's `tc_flow_match.honk` report "cannot
bind the payload of resizable ... by reference" for any resizable ADT, and
both their baselines list the case.
`honki/check/patterns.honk` rejects it only when the scrutinee is a `var`
local's own storage (`var_owned`), and accepts `named_result_adt_tail`.

Options: §8.1 forbids the binder only where a whole assignment can reach
the scrutinee (the case stands; implementations narrow the rule), or it
forbids it everywhere (the case binds `Many m` by value, and honki drops
the `var_owned` condition).
