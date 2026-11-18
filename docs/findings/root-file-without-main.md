# What running a root file without `program main` does is unstated

`tests/syntax/extern_block_dump.honk` is an ok case with no `program
main` (it declares only `extern` functions) and expects `exit: 0` and
empty `stdout`. `docs/design/language/11.1-modules-and-globals.md`
("Execution begins at `program main(args: const u8[:][:])` or `program
main()` ... in the root file's global namespace") and
`docs/design/language/11.3-programs.md` say where execution begins, but
not what a root file without one is: a valid program that does nothing,
or an error when it is built or run. `docs/rules/testing.md` runs every
accepted ok case.

`honki check` accepts the case; `honki run` reports "honki: no function
main" (`honki/driver/suite.honk` fails a case without `main`).

Options: a root file without `program main` is a library, which `check`
accepts and a run treats as exiting 0 with no output (the case stands);
or building or running it is an error (the case becomes a check-only
case, e.g. a tool case running `check`).
