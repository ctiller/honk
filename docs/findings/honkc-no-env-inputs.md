# honkc reads no environment variable: drop HONK_STDLIB and HONK_CC

The project owner has banned honkc from reading environment variables
(a command's options are its only configuration; no document in `docs/`
says so yet), and the gate's `noenv` item
(`honkc/gate/noenv.py`) fails on every read. The spec and the acceptance
suite still name two as inputs:

- `docs/design/07.1-commands.md` §7.1, "A command's inputs are ... and the
  environment variables `HONK_STDLIB` (language §11.1) and `HONK_CC` (the
  C compiler `build` runs ...)".
- `docs/design/language/11.1-modules-and-globals.md` §11.1, import
  resolution step 3: "In the standard library (`--stdlib <dir>`,
  `HONK_STDLIB`, or `stdlib/`)".
- `docs/rules/testing.md` (tool cases): the runner runs the command
  "with `HONK_STDLIB` naming the repository's `stdlib/`".
- `tests/tools/build_default_output.honk`: `command: ["build", "{case}"]`
  with `import os` and no `--stdlib`, so it passes only when honkc finds
  the standard library through `HONK_STDLIB` (exit 1, "cannot find the
  module os", without it).

Questions:

1. Should §7.1 drop `HONK_STDLIB` and `HONK_CC` from a command's inputs,
   and §11.1 step 3 read "`--stdlib <dir>`, or `stdlib/`"?
2. How does `build` name the C compiler without `HONK_CC`: an option
   (for example `--cc <path>`), a fixed search, or both?
3. Should testing.md's tool runner pass `--stdlib <repo>/stdlib` on the
   command line instead of setting `HONK_STDLIB`, or should
   `tests/tools/build_default_output.honk` add `--stdlib` to its
   `command` (its program needs `import os` for `print`)?
