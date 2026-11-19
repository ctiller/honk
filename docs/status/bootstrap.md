# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `8aa97ba8` is 132 failures in `honk0` and 140 in
`honkc` (139 language cases plus one tool-oracle defect), one fewer
in each than the pre-fix binaries on this same refreshed corpus
(133 and 141), with no new failures.
The closed case rejects a lifetime label used as a variable name; both compilers
previously accepted it.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4944-file corpus
  records 132 remaining failures and no unlisted failures or stale
  baseline entries. Strict native acceptance passes against the reduced
  baseline in the workspace gate. All 30 supported tool cases pass in
  isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 105 known and 34 unlisted
  failures; the gate fails. Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 139 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `113cffe7` compiles
  through honkc and strict native C99. Emission took 207.05 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `113cffe7`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 87.41 seconds on one CPU.
* **Focused acceptance**: six cases covering lifetime labels, ordinary identifiers,
  lifetime annotations and relations, and character literals pass in honk0
  JIT/native and honkc native execution. This result is reused from
  `7418c9cc`: compiler sources, stdlib and these cases are unchanged.
* **Sanitizers**: the block-parameter program emitted by both compilers at
  `d462a635` produced its expected output and exit under ASan/UBSan without
  reported errors. Sanitizers were not rerun for this lexer/parser change.
  Alternate stacks and their unwinding remain unsupported by ASan; the cached
  honkc runtime was not fully instrumented. These runs do not establish
  complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,530,515 bytes, SHA-256
  `674a14c4a1383f1a1cb3d21e718d82575aa3d8e73b9de60e98504b38f40fd2c9`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 33.61 seconds;
  honkc took 66.76 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
