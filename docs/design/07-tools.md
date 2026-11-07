# 7. Tools

`honkc` is used through a command line (§7.1) and a language server (§7.4).
This section is that interface's contract, tested by tool cases
([testing.md](../rules/testing.md#tool-cases)); `honk0` implements the
subset in §7.6 with the same meaning. Where a choice is open, the interface
does what `cargo`, `rustc`, and `clang` users already expect. The commands `lex`, `parse`, and
`dump` are debugging aids, not contract: their output may change freely.

## 7.1 Commands

`honkc <command> [options] [files]`. A source file's imports resolve as
language §11.1 says, against the installation's standard library or
`--stdlib <dir>`.

| Command | Does | Writes |
|---|---|---|
| `check <files>` | parses, resolves and checks the files (types, rights, rows, proofs) | nothing |
| `build <file> [-o <out>]` | compiles a program to a native executable (by default the file's name without `.honk`, in the working directory), or to C99 when `<out>` ends in `.c`; `--lib` builds a library (language §7.11) | `<out>` |
| `run <file> [-- <args>]` | builds a program and runs it with `<args>`, its standard streams those of the command | nothing that remains |
| `test [--root <dir>]` | runs the acceptance suite under `<dir>` (default `.`) as testing.md says, reporting each failure and a summary line | nothing under `<dir>` |
| `obligations <files>` | lists every proof obligation (§7.5) | nothing |
| `generate-fuzzers <files> -o <out>` | writes one admit-mode program with a fuzzer per obligation discharged by `fuzz` (§6.2) | `<out>` |
| `lsp` | serves the language server on standard input and output (§7.4) | nothing |
| `help` | prints usage to standard output, as `--help` or `-h` does anywhere | nothing |

Options:

* `--version` (or `-V`): prints `honkc <version>` and exits.
* `--admit`: every proof is assumed, as `by sorry` (§6.2); contracts keep
  their meaning. Without it, `check`, `build`, `run`, and `test` check
  proofs.
* `--stdlib <dir>`: the standard library to resolve against.
* `--message-format json`: diagnostics in the JSON form of §7.2, and
  `obligations` in that of §7.5.
* `--color auto|always|never`: colored diagnostics; `auto`, the default,
  colors only a terminal.

A command reads only its input files, their imports, and the standard
library (and, for `test`, the suite under its root), and writes only the
files the table names, removing any temporary files it makes. With the same
inputs and options, every command but `run` writes the same bytes on every
host, whatever its thread count or environment (§6.3's fixed point needs
it).

## 7.2 Diagnostics

Each error is reported on standard error as one line,

```text
<path>:<line>:<column>: error: <message>
```

and a warning as `warning:` in its place. `<path>` is the file as named on
the command line, or for an imported module the path it resolved to,
relative to the working directory. Lines and columns count from 1; a column
counts Unicode scalar values. Lines that follow a diagnostic and begin with
whitespace (notes, source excerpts) are not contract.

A rejected input reports every error the compiler finds, in source order
(files in command-line order, then imports in resolution order). The first
is the error acceptance cases fix (`line`, `column`, `message`); each later
one stands on its own, never only a consequence of an earlier one, but which
later errors are found is not contract.

Under `--message-format json` each diagnostic is instead one line of JSON
on standard output, as `cargo` writes them, `{"level": "error", "file":
<path>, "line": <n>, "column": <n>, "message": <message>}`, with `level`
`"error"` or `"warning"`, and no other members.

## 7.3 Exit status

| Status | Meaning |
|---|---|
| 0 | success |
| 1 | an input was rejected (an error was reported), or a test or fuzzer failed |
| 2 | the command line is invalid (a usage message goes to standard error) |
| 101 | an internal compiler error (`internal error: <message>` on standard error), as `rustc` exits on one |

`run` exits as its program does once it is built. Warnings never change the
status.

## 7.4 Language server

`honkc lsp` speaks the Language Server Protocol 3.17 over standard input and
output, with full document sync, and answers:

* `initialize`, `shutdown`, `exit`, and `textDocument/didOpen`, `didChange`
  and `didClose`;
* `textDocument/publishDiagnostics`, sent after each change: the diagnostics
  `check` reports for the document (§7.2), positions converted to the
  protocol's 0-based UTF-16 form;
* `textDocument/hover`: a Markdown code block holding the type, in source
  syntax with its right (language §2.4, §9.6), of the expression at the
  position, or the row of the call there;
* `textDocument/definition`: the declaration the name at the position
  resolves to;
* `honk/obligations`, with a `textDocument` parameter: the document's
  obligations in §7.5's JSON form.

Any other request is answered `MethodNotFound`.

## 7.5 Obligations

`honkc obligations <files>` prints one line per proof obligation, in source
order, then a summary:

```text
<path>:<line>:<column>: <kind> <tier>
<n> obligations: <a> proven, <b> fuzz, <c> sorry, <d> unverified, <e> unimplemented
```

`<kind>` names what is to be shown (`requires`, `ensures`, `invariant`,
`decreases`, `assert`, `demand`, or a property of `verified`, proofs §4.1),
and `<tier>` is the evidence this run establishes for it (proofs §4.4).
Under `--admit` every proof and `fuzz` discharge counts as `sorry`. Under
`--message-format json` each obligation is a JSON line `{"file", "line",
"column", "kind", "tier"}`, and the summary `{"counts": {<tier>: <n>,
...}}`.

## 7.6 `honk0`'s subset

`honk0` implements `check`, `build`, `run`, `test`, `help`, and `--version`
as §7.1 says, diagnostics' line form (§7.2), and exit status (§7.3). It
erases the proof language (§6.1), so it always runs as `--admit`, and it has
no `obligations`, `generate-fuzzers`, `lsp`, or `--message-format json`. A
tool case for a command outside this subset is not run by `honk0`.
