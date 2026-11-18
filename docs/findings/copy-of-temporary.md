# Whether copy() of a temporary is an error is unstated

`tests/errors_tc/copy_of_rvalue.honk` expects `copy(make())` to be rejected
with "copy of a temporary: the value is fresh already". But
`docs/design/language/04.1-values-and-passing.md` §4.1 calls `copy(x)` "a
fresh copy of the stored value" without making a copy of anything else
an error, and `docs/design/language/12-builtins-and-stdlib.md` gives
`copy(x: T) -> T` for any `x`.

Evidence: no spec text rejects `copy` of an rvalue; `honki check`
accepts the case.

Options: (a) §4.1 states that `copy` takes a place (a variable, field or
element), its argument an error otherwise; (b) `copy` of an rvalue is
allowed (perhaps with a warning), and the case is removed.
