# Testing

## Acceptance

The durable assets are the specification/design (`docs/design/`) and reviewed
language tests (`tests/`). Implementation follows a ladder of these tests; under
[the rebuild rule](README.md#rebuild), it can be rewritten freely without rewriting
the language to match it.

| Directory | Role |
|---|---|
| `docs/design/`, `docs/rules/`, `honki/` | Durable language, effect, proof, target, and repository contracts |
| `tests/` | Durable Honk inputs, handwritten oracles, negative controls, and rejection diagnostics |
| `crates/honk0/`, `crates/lean-kernel/`, `honkc/`, `stdlib/` | Replaceable implementation and library code (<= 750 LOC per file) |

Compiler code, internal APIs, and component checks are replaceable; acceptance behavior
survives their rewrites. Retain useful checks or replace their evidence, moving
behavioral regressions into the end-to-end corpus. Old unit tests are not an
implementation contract.

An acceptance case is a `.honk` file under `tests/` whose frontmatter
([language §2.1](../design/language/02-lexical-structure.md#21-source-frontmatter))
links it to the specification sections it tests and states its oracle. Its
keys are `spec` (a list of `docs/design/` heading links), `expect` (`"ok"`,
`"reject"`, `"helper"` for a module other cases import, which must parse, or
`"tool"`, below), `command`, `files`, `writes`, and `wrong_writes` (lists of
strings, on tool cases only), `stdin` (on tool cases only),
`stdout`, `wrong_stdout`, `stderr`, `wrong_stderr` (strings, the last two
read as lists of lines), `exit`, `wrong_exit`, `line`, `column` (integers),
`counterpart`, `phase`, `message`, `warnings`, `witness` (strings), and `timeout` (`"short"`,
`"moderate"`, `"long"`, or `"eternal"`):

```honk
---
spec: ["docs/design/language/02-lexical-structure.md#2.1"]
expect: "ok"
stdout: """
    42
    """
wrong_stdout: """
    41
    """
---
```

`honk0 test` and `honkc test` implement the acceptance runner directly,
passing each test case through the compiler, executing positive cases in-process
via `libtcc` (`--jit`) or through emitted C99 and the native toolchain, and
checking that every `spec` entry resolves to a heading in `docs/design/`. Each
run gives its programs a fresh, empty working directory of its own, so
concurrent runs share no scratch files, and an empty standard input. The contract is compilation acceptance
or rejection and native exit status, stdout, stderr, and declared file effects.
Standard output is compared with `stdout` and `wrong_stdout` exactly, trailing
newlines included: a raw string's final newline is an empty last content line
(language §2.2).
ASTs, generated C text, internal tables, and checker phases are not rewrite
contracts.

`honki` is not a compiler and emits no C: it judges each case with the
reference checker and runs each accepted program by interpretation
([targets §5.1](../design/05-reference-semantics.md)), comparing the run's
outcome and output trace with the same oracles. It runs ok and rejection
cases, not tool cases.

## Tool cases

A tool case tests the tool interface ([tools §7](../design/07-tools.md)): a
`.honk` file under `tests/tools/` with `expect: "tool"`, whose `command` (a
list of strings) is the command line after the tool's name, `{case}`
standing for the case file's name. The runner copies the case, and each of
its `files` (repository paths) under its file name, into a fresh working
directory, and runs the command there with the compiler under test,
`HONK_STDLIB` naming the repository's `stdlib/`, `stdin` (empty when
absent) as standard input, and standard error not a terminal. It then
compares:

* standard output with `stdout`, exactly, when given;
* standard error with `stderr`, as for other cases (below), when given;
* the status with `exit` (0 when absent);
* when `writes` is given, the files new in the directory or below it, named
  by their paths relative to it (directories are not listed), with `writes`,
  as a set.

Each comparison it makes has a `wrong_` control that must not match
(`wrong_writes` fails to match when its set differs). `honki` runs no tool
cases. Of the compilers, only `honk0` skips
cases, those whose command or options tools §7.6 leaves out of its subset;
`honkc` runs every tool case.

## Growing the corpus and rebuilding

Every fix starts with a failing example, before implementation changes. Write
a small source case and its intended frontmatter oracle, run it against the
unchanged implementation, and observe the failure.

Then rewrite the smallest subsystem that owns the problem, make that same
example pass, and run the existing acceptance suite. A series of partial
rewrites is the normal way forward: implementation, internal interfaces,
representations, and unit tests are ephemeral. Replace a representation that
causes repeated exceptions or duplicated work rather than preserving it with
another patch. Keep every implementation file within the 750 LOC cap by simplifying
first and splitting along clean module boundaries when needed. Write expectations
from the language specification, never by blessing current compiler output.

Every new success case has a meaningful negative oracle control (`wrong_stdout`,
`wrong_stderr`, or `wrong_exit`) in its frontmatter. `stderr` and `wrong_stderr`
are lists of lines: the first needs each non-empty line somewhere in stderr, and
the second, which must have one, matches when all of its lines are there.
Capture the native or JIT run once; compare that capture with the correct
expectation and the wrong one.
Correct comparison must succeed and wrong comparison must fail.

Compilers print each warning the language defines on standard error as
`<path>:<line>:<column>: warning: <message>`. A case's `warnings`, read as a
list of lines of the form `<line>:<column>: <text>`, must match the
compilation's warnings exactly, one line per warning in source order, each
message containing its text; `warnings: ""` expects none, and a case without
the key leaves warnings unchecked.

Rejection tests (`expect: "reject"`) declare `counterpart` (a valid neighbor test)
along with `phase`, `line`, `column`, and `message` in frontmatter, requiring the
valid counterpart to compile and the invalid input to exit 1 with an appropriate
diagnostic and no partial C output emitted. Proof-only rejection tests use
`phase: "proof"`, which `honk0 test` (`--admit`) skips after checking earlier
phases and `honkc test` enforces. Its `witness`, if any, is a call of one of
its functions with literal arguments on which `honki`, with an empty tape,
records the obligation at `line` and `column` false (targets §5.2); `honki`
judges only such cases, and compilers ignore the key.

## Baselines

The tests are the backlog. A defect or missing feature is recorded as an
acceptance case with its intended oracle plus an entry in its compiler's
baseline, `tests/baseline/<compiler>.txt`: one repository-relative case path
per line, or `native: <path>` for a case that fails only through emitted C;
blank lines and lines starting with `#` are ignored.

* A listed case that fails is a known failure and does not fail the run; an
  unlisted case that fails does.
* In a full run (`test` or `test --native`), a listed case that passes fails
  the run until its entry is removed, so a baseline only shrinks. A
  phase-limited run (`--parse`, `--typecheck`) tolerates listed failures
  without that check.
* A baseline excuses what the compiler does with a case, never the case's
  own form: unparseable frontmatter, a key this document does not name or of
  the wrong type, an unresolved `spec` link, a rejection case without a
  `phase` of `"parse"`, `"typecheck"`, or `"proof"`, or a missing or invalid
  `counterpart` fails the run, listed or not. A counterpart may itself be
  listed: its failure is then known, and its rejection case stands on its
  own diagnostic until the counterpart compiles.
* Removing an entry needs no review. Adding one is a contract change,
  reviewed with the case it names ([review.md](review.md)), or as a set in a
  [large change](review.md#large-changes).
* Lines `## shared`, `## lag`, `## unsound`, and `## incomplete` divide a
  baseline into sections, and every entry is in the first that fits:
  `shared` when every other implementation's baseline lists it (`honki`
  counts once `tests/baseline/honki.txt` exists); `lag` when
  another implementation passes it with every phase checked; `unsound` for
  a rejection case the implementation accepts; `incomplete` otherwise.

## Adequacy

The suite is large enough when every branch of the reference checker's and
`honki`'s code ([targets §5](../design/05-reference-semantics.md)) is reached
by some case. `honk0` and `honkc` are driven toward the same full branch
coverage in periodic rounds, and `docs/status/` records each one's coverage.
Mutation testing (a flipped comparison, a dropped check, a swapped outcome
that no case notices) is one way to find the cases to add. Cases take their
oracles from the specification's prose. Once `honki` is fully covered,
generated programs may take it as their oracle to test the compilers.

Coverage work proceeds in rounds: each implementation's behavior that no case
reaches is collected, the collections are consolidated into questions where
the specification is silent, and the answered questions are written as cases.

## Compiler stages

Progress is measured deterministically across four stages:

1. **`honk0`**: `cargo run --bin honk0 -- test` runs the acceptance suite through `honk0`
   (with proof syntax parsed and erased under `--admit`).
2. **`honkc0` (stage 1)**: `cargo run --bin honk0 -- build honkc/main.honk -o build/honkc0`
   builds the Honk compiler from source, and `build/honkc0 test` runs the acceptance and
   proof suites.
3. **`honkc` fixed point (stages 2 and 3)**: `build/honkc0 build honkc/main.honk -o build/honkc`
   and `build/honkc build honkc/main.honk -o build/honkc_stage3` must emit byte-identical C
   and DAG-shared Lean kernel proof artifacts, verified by both `honkc` and `crates/lean-kernel`.

4. **`honki`**: the reference checker and interpreter run the acceptance
   suite's ok and rejection cases by interpretation, with their own baseline,
   `tests/baseline/honki.txt`.

Target under one second for the built acceptance workload via in-process `libtcc` JIT.
