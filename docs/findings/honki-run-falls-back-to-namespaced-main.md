# honki runs a namespace's `program main` when the root file has no global one

`docs/design/language/11.1-modules-and-globals.md` (Entry point):
execution begins at the root file's `program main` of the global
namespace. `honki/honki.honk` (`find_fn`) returns that entry when there
is one, else any function named `main`; `honki/check/dupnames.honk`
(`entry_main`) rejects only a root file whose own `program main` is
namespaced.

Evidence: a root file with no `program main` that imports

```honk
namespace own;
pub fn value() -> i64 { 4 }
program main(args: const u8[:][:]) / { Stdio, Foreign } { print("own::main ran"); }
import os;
```

is run by `honki run`, printing `own::main ran`; `honk0 run` and
`honkc run` reject it ("a program needs exactly one global program
main"). With a global library's `program main` imported instead, honki
exits 2 ("no function main").

Fix: `find_fn` returns only the entry for `main`, and `run` reports a
root file without one. Whether `check` rejects it too is
`docs/findings/honki-namespaced-main-at-check.md`.
