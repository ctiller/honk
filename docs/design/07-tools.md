# 7. Tools

`honkc` is used through a command line (§7.1) and a language server (§7.4).
This section is that interface's contract, tested by tool cases
([testing.md](../rules/testing.md#tool-cases)); `honk0` implements the
subset in §7.6 with the same meaning. Where a choice is open, the interface
does what `cargo`, `rustc`, and `clang` users already expect. The commands
`lex`, `parse`, and `dump` are debugging aids, not contract: their output
may change freely.

## 7.1 Commands

`honkc <command> [options] [files]`. A source file's imports resolve as
language §11.1 says.

| Command | Does | Writes |
|---|---|---|
| `check <files>` | parses, resolves, and checks the files (types, rights, rows, proofs); on a demand file alone it also prints §7.5's summary line | nothing |
| `build <file> [-o <out>]` | compiles a program to a native executable (by default the file's name without `.honk`, in the working directory), or to C99 when `<out>` ends in `.c`; `--lib` builds a library for a C host, and `--header <h>` also writes its header (language §7.11) | `<out>`, `<h>` |
| `run <file> [-- <args>]` | builds a program and runs it with `<args>`, its standard streams those of the command | nothing |
| `test` | runs the acceptance suite of the repository at `--root <dir>` (default `.`) as testing.md says: each failure on standard error, then a summary line on standard output | nothing |
| `obligations <files>` | checks the files as `check` does and lists every proof obligation (§7.5) | nothing |
| `generate-fuzzers <files> [-o <out>]` | writes one self-contained admit-mode program (default `fuzz_main.honk`) with a fuzzer per obligation discharged by `fuzz` (stages §6.2) | `<out>` |
| `lsp` | serves the language server on standard input and output (§7.4) | nothing |
| `help` | prints usage to standard output, as `--help` or `-h` does after any command | nothing |

Options:

* `--version` (or `-V`): prints the tool's name and version
  (`honkc 0.1.0`) and exits.
* `--admit`: every proof is assumed, as `by sorry` (stages §6.2); contracts
  keep their meaning. Without it, `check`, `build`, `run`, `test`, and
  `obligations` check proofs and run `fuzz` discharges.
* `--stdlib <dir>`: the standard library to resolve against.
* `--message-format json`: diagnostics in the JSON form of §7.2, and
  `obligations` in that of §7.5.
* `--color auto|always|never`: colored diagnostics; `auto`, the default,
  colors only a terminal.
* For `test` only: `--native` runs programs through emitted C99 and the host
  C compiler rather than in-process, and `--parse` or `--typecheck` stops
  each case after that phase.

A command's inputs are its files, their imports, the standard library, its
options, and the environment variables `HONK_STDLIB` (language §11.1) and
`HONK_CC` (the C compiler); for `test`, also the repository under its root.
It writes only the files the table names and removes any temporary files it
makes. With the same inputs, its text outputs are byte-identical on every
host: diagnostics, standard output, emitted C99, and generated programs
(stages §6.3's fixed point rests on this). An executable need only behave
the same.
