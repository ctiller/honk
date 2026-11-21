# A default's non-fixed value is not a live temporary in cycle checks

`docs/design/language/07.1-declarations-and-generics.md` says §7.8 treats a
parameter's default as the omitted call argument, and
`docs/design/language/07.8-recursion.md` forbids a call into a recursive
cycle while a non-fixed temporary of the statement evaluated before it is
live. `honki/check/cycles.honk` walks a call's omitted defaults for the
call graph and for calls inside them (`default_kids`), but `find_temp`
does not count a default's value as one of the call's temporaries.

With `fn label(s: u8[] = mk()) -> i64 { s.len }` and `mk() -> u8[]`,
`fn r(n: i64) -> i64` returning `label() + r(n - 1)` is accepted and prints
4 from `r(2)` (exit 0). Writing the argument, `label(mk()) + r(n - 1)`,
is rejected at 4:68: "r calls into its recursive cycle while the
non-fixed-size temporary mk() (evaluated at line 4) is live".

Fix: count each omitted default as an argument temporary in `find_temp`;
a reject case with the default form is needed first.
