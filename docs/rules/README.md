# Rules

How this repository is worked on: the documents and the work here,
checking changes in [review.md](review.md), and the acceptance contract in
[testing.md](testing.md).

Only the owner changes the rules; where one doesn't cover a case, use
judgment and say so in the commit message. Answer an objection by fixing
the change, not by adding a clause.

## Conciseness

Never write a paragraph for something that could be a sentence. Say it
once, say it short; a paragraph that could have been a sentence is a
regression. Compress or simplify before splitting a file.

## Ontology

| Kind | Where | Says |
|---|---|---|
| design | `docs/design/` | what must be |
| findings | `docs/findings/` | what is broken or undecided in `docs/design/`, `docs/rules/`, `honki/`, or `tests/` |
| rules | `docs/rules/` | what must be, about the repository itself |
| status | `docs/status/` | what is |
| history | git | what was, and why it changed |

* **Design** is the thing itself, with no history: "a reference is stable
  for the life of the value beneath it", not "we decided" or "used to".
  Forward-looking notes are fine, such as a design debt and the candidate
  designs for paying it. A rejected alternative may stay when it stops
  someone re-proposing it.
* **Findings** are open contract defects (contradictions, ambiguities, missing
  rules, `honki/` bugs, or defective test oracles), one `<slug>.md` file each,
  removed once fixed; never compiler implementation lag (`tests/baseline/`).
* **Status** is a summary: per component, what exists, the command that
  checks it, and the last result. No plans. It never describes what code
  or tests do; they say that themselves. Replace status; don't append to it.
* **History** is git: no changelogs, decision logs, or review reports in
  `docs/`. Commit messages carry the why.

A `README.md` elsewhere is an index and makes no claims of its own.

## Size caps and code hygiene

* **Design documents (`docs/design/`)**: at most **7 KB** per file. Each
  top-level section is one file with its subsections unless it exceeds
  7 KB; then each subsection is its own file.
* **Findings (`docs/findings/`)**: at most **2 KB** per `<slug>.md` file,
  starting with `# ` and citing at least one backticked path in `docs/`,
  `honki/`, or `tests/`.
* **Other documents (`docs/`)**: at most **10 KB** per file.
* **Code files (`crates/`, `honkc/`, `honki/`, `stdlib/`)**: at most
  **750 lines of code (LOC)** per file. `#[path]`, `include!`,
  `include_str!`, `include_bytes!`, C `.inc`/`.c` `#include` stitching,
  numbered file shards (`_part1`, `_part2`), and lint-suppression
  attributes (`#[allow(...)]`, `#![allow(...)]`) are banned: split along
  real module boundaries and fix warnings at their root cause.
* **Formatting and static analysis**: all Rust code must be `rustfmt` clean
  (`cargo fmt --all -- --check`) and `clippy` clean with warnings denied
  (`cargo clippy --workspace --all-targets -- -D warnings`). All emitted or
  checked C code must be formatted cleanly and compile without warnings under
  `-std=c99 -pedantic -Wall -Wextra -Werror`.

## Rebuild

Implementation is ephemeral; end-to-end acceptance behavior is the durable
contract. Work through a series of partial rewrites. Before fixing anything,
produce and run the failing example required by [testing.md](testing.md).
Then rebuild the smallest subsystem that owns the problem from its design and
acceptance cases. Git preserves the old implementation.

Replace internal representations, interfaces, and unit tests when that makes
the implementation simpler. Neighbors are in scope when an interface changes;
do not accumulate compatibility layers or special cases merely to preserve
old structure. Keep the failing case and its intended oracle, make it pass,
and run the existing acceptance suite. If the design or a test is
contradictory, ambiguous, or wrong, file a finding in
`docs/findings/<slug>.md` (without picking between undecided design options)
rather than inventing a rule or copying the old code.

## Shared machines

Every build, compiler, interpreter and suite run, a review's included, runs
under a memory cap with no swap (for example `systemd-run --user --scope
-p MemoryMax=8G -p MemorySwapMax=0`), and a single program under a timeout:
one runaway process can take down every session on the machine.

## Neutrality

Nothing in the repository names, configures, or depends on a model, vendor,
or agent product: no agent configuration files, no names in documents,
code, tests, or commit messages, no attribution or co-author trailers.
Roles are described by what they must do. Build tools (compilers, git,
cargo) are dependencies, named in status.
