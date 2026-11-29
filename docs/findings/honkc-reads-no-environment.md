# honkc reads no environment variable; the spec still names two

Craig (2026-11-29): honkc is banned from reading environment variables.
honkc now reads none (`honkc/gate/noenv.py` at 0).

The spec still lists environment inputs:

- `docs/design/07.1-commands.md` ("A command's inputs are ..."): "the
  environment variables `HONK_STDLIB` (language §11.1) and `HONK_CC` (the C
  compiler `build` runs ...)".
- `docs/design/language/11.1-modules-and-globals.md` step 3: "In the
  standard library (`--stdlib <dir>`, `HONK_STDLIB`, or `stdlib/`)".
- `docs/rules/testing.md` "Tool cases": the runner runs the command with
  "`HONK_STDLIB` naming the repository's `stdlib/`". honkc's runner now
  passes `--stdlib <root>/stdlib` after the command's name instead
  (honkc/driver/stage_tools.honk).

What honkc does in their place: `--stdlib <dir>` (default `stdlib`);
`--cc <compiler>` (hidden; default the first of `cc`, `gcc`, `clang` that
starts, spawned by name); temporaries under `/tmp`; the compile cache is a
directory of the command's own, removed when it ends (07.1: "writes only the
files the table names and removes any temporary files"), so nothing persists
between commands.

For the spec: 07.1 drops the two variables (and names `--cc` among the
options, if it is to be public), 11.1 step 3 drops `HONK_STDLIB`, and
testing.md's tool-case runner passes `--stdlib`.
