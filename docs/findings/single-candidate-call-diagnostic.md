# Which error a call whose only visible candidate does not match gives

Three cases expect "no matching overload for call to f" at the call where
only one function of the name is visible from the call:
`tests/coverage/tcc_unify_empty_not_array.honk` (`f([])`, `fn f(x: i64)`),
`tests/errors_tc/ns_no_merge.honk` (a::f hides the global f) and
`tests/errors_tc/namespace_overload_hidden.honk` (n::twice hides
::twice). `honki/check/overload.honk` chooses among a name's functions
only when there are several (a block's set aside), so it checks the one
argument against its parameter and reports "expected a value of type
i64, got []" (or `bool`/`u8[:]` vs `i64`) at the argument, as other cases
of one-function calls expect. `docs/design/language/07.1-declarations-and-generics.md`
and §11.1 say a set hides an outer set but word no diagnostic; §7.7 uses
"no matching overload" only for generic arguments no `T` fits.

Fix (undecided): say in §7.1 whether a call of a set of one is resolved
as a set (always "no matching overload", at the call) or as a direct call
(the argument's mismatch), and align the cases to it.
