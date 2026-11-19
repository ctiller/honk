# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `5a26254e` is 126 failures in `honk0` and 134 in
`honkc` (133 language cases plus one tool-oracle defect), five fewer
in each than the pre-fix binaries on this same refreshed corpus
(131 and 139), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4952-file corpus
  records 126 remaining failures, no unlisted failures, and five stale
  baseline entries, removed before the workspace gate. Strict native acceptance
  passes against the reduced baseline in the workspace gate. All 30 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 110 known and 23 unlisted
  failures; the gate fails. The five pool-member rejection cases now pass.
  Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 133 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `de29d62d` compiles
  through honkc and strict native C99. Emission took 176.84 seconds and
  peaked at 4.58 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `de29d62d`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 107.97 seconds on one CPU.
* **Focused acceptance**: five existing pool-member rejection cases and their
  two valid counterparts pass in honk0 JIT/native and honkc native execution.
* **Sanitizers**: at `c035733b`, the inline local-pool case emitted by both
  compilers matched its output and successful exit under ASan/UBSan without reported
  sanitizer errors. Alternate stacks and unwinding are not fully supported by
  ASan; the cached honkc runtime
  was not instrumented. This is focused evidence, not complete memory-safety
  coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,777,470 bytes, SHA-256
  `c52f43e206726fc8e2de4716dac6ace75f611c29beddde7bfa4ae9286f7ebea7`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 57.05 seconds;
  honkc took 91.97 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
