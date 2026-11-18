# Whether an imported library's ignored `program main` is still checked is unstated

`docs/design/language/11.1-modules-and-globals.md` (Entry point) says
"An imported library's `program main` is ignored", and §7.1 that every
non-generic function is checked whether or not a call reaches it.
`honki/check/decls.honk` (`imported_main`) leaves such a main out of the
program entirely, so its body is never checked.

Evidence: with `blib.honk` declaring `fn bval() -> i64 { 9 }` and
`program main(...) / { Stdio, Foreign } { let x: i64 = "no"; }`, a root
file importing it and printing `bval()` is accepted and run by honki
(prints `9`); honk0 and honkc reject it at `blib.honk:2:72` ("expected a
value of type i64, got const u8[:]"). `tests/syntax/imported_main_lib.honk`
has a valid body, so no case decides this.

Options: (a) ignored means not declared and not checked; (b) it is
neither the entry point nor a declaration of `main`, but its body is
checked as any program's.
