# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `4a10c2d5` is 128 failures in `honk0` and 136 in
`honkc` (135 language cases plus one tool-oracle defect), one fewer
in each than the pre-fix binaries on this same refreshed corpus
(129 and 137), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4944-file corpus
  records 128 remaining failures, no unlisted failures, and one stale
  baseline entry, removed before the workspace gate. Strict native acceptance
  passes against the reduced baseline in the workspace gate. All 30 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 103 known and 32 unlisted
  failures; the gate fails. Its resolved handled-global baseline entry was
  removed after the focused case passed. Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 135 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `9a1b2953` compiles
  through honkc and strict native C99. Emission took 240.49 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `9a1b2953`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 132.24 seconds on one CPU.
* **Focused acceptance**: eight existing cases covering handled global bindings,
  nested handlers, initializer scope, constants, generic shadowing and `const for`
  pass in honk0 JIT/native and honkc native execution.
* **Sanitizers**: the handled-global case emitted by both compilers matches
  its `115` oracle under ASan/UBSan without reported errors. Alternate stacks
  and unwinding are not fully supported by ASan; the cached honkc runtime
  was not instrumented. This is focused evidence, not complete memory-safety
  coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,605,681 bytes, SHA-256
  `95270dead1d6d05dbec4abb96500eb0d2d52a93b2882781a1b024bb3aaa27bed`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 65.05 seconds;
  honkc took 90.03 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
