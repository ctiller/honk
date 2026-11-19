# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `e9711c4a` is 131 failures in `honk0` and 139 in
`honkc` (138 language cases plus one tool-oracle defect), one fewer
in each than the pre-fix binaries on this same refreshed corpus
(132 and 140), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4944-file corpus
  records 131 remaining failures, no unlisted failures, and one stale
  baseline entry, removed before the workspace gate. Strict native acceptance
  passes against the reduced baseline in the workspace gate. All 30 supported tool cases pass in
  isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 105 known and 33 unlisted
  failures; the gate fails. Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 138 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `9af04c25` compiles
  through honkc and strict native C99. Emission took 209.67 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `9af04c25`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 421.00 seconds on one CPU.
* **Focused acceptance**: `tests/codegen/relative_reference_of.honk` passes
  in honk0 JIT/native and honkc native execution, including its expected output.
* **Sanitizers**: the same program emitted by both compilers matches its oracle
  under ASan/UBSan without reported errors. Alternate stacks and unwinding are
  not fully supported by ASan; the cached honkc runtime was not instrumented.
  These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,538,510 bytes, SHA-256
  `a9dd156b5522c35fef22750c01458aeca76c678284e358bb22cb9e8d7399028a`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 70.73 seconds;
  honkc took 353.65 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
