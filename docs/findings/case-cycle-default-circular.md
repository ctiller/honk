# cycle_result_in_default's cycle runs through a default, which §7.1 forbids

`tests/errors_tc/cycle_result_in_default.honk` expects §7.8's "build calls
into its recursive cycle through build, whose non-fixed-size result would
land in a temporary here" at `label`'s default `build(dec())`, where
`build` calls `label()` omitting that parameter. That makes a call cycle
through the default: `label`'s default calls `build`, which evaluates
`label`'s default again.
`docs/design/language/07.1-declarations-and-generics.md` says "Defaults
cannot form circular call cycles", so the program is rejected for that
reason before §7.8 applies, and the message the case expects is not the
one that rule gives. Whether the sentence means only a default naming its
own function, or any call cycle a default takes part in, is unstated.

Evidence: `honki check` exits 0 on the case, and also on
`fn a(x: i64 = b(1)) -> i64 { x }` with
`fn b(n: i64) -> i64 { if n <= 0 { return 0; } return a(); }` (where
`b(3)` calls `a()`, whose default calls `b(1)`, which calls `a()` again).
`honki/check/defaults.honk` (`enter_default`) rejects only a default re-entered while it is itself being checked.

Options: §7.1 says what a circular default call cycle is (then the case
expects that rule's message, and `honki` judges it over the call graph);
or §7.1 allows defaults in recursive cycles and §7.8 treats a default as
its call's argument (then the case stands).
