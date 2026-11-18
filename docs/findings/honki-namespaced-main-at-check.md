# Whether `check` rejects a root file's namespaced `program main` is unstated

`honki/check/dupnames.honk` (`entry_main`) rejects, in every command, a
root file whose only `program main` is in a namespace ("a program needs
exactly one global program main"), as `tests/errors_tc/ns_main_namespaced.honk`
expects. `docs/design/language/11.1-modules-and-globals.md` (Entry point)
says only where execution begins, and `docs/design/07.1-commands.md` says
`check`'s files "need not hold a `program`".

Evidence (honki at `908ac82e`): `honki check` exits 0 on a root file with no
program and on `namespace app; program render() / {} { }`, but exits 1 on
`namespace app; program main(args: const u8[:][:]) / {} { }`, though all
three lack an entry point.

Options: (a) §11.1 makes a root file's non-global `program main` an
error; (b) only `build`/`run` reject a root file without a global
`program main`, and the case is judged by one.
