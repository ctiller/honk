# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `c26a1d97` is 115 failures in `honk0` and 123 in
`honkc` (122 language cases plus one tool-oracle defect), five fewer
in each than the pre-fix binaries on this same corpus
(120 and 128), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4952-file corpus
  records 115 remaining failures and no unlisted failures. The five
  passing entries identified by that run were removed from the baseline.
  Strict native acceptance passes against the reduced baseline in the workspace
  gate. All 30 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 99 known and 23 unlisted
  failures; the gate fails. The five pool-escape rejection cases now pass.
  Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 122 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `0e378a87` compiles
  through honkc and strict native C99. Emission took 196.58 seconds and
  peaked at 4.58 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `0e378a87`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 146.39 seconds on one CPU.
* **Focused acceptance**: six existing rejection cases and eight valid programs,
  including nested handlers, fresh bindings and bounds checks, pass in honk0
  JIT/native and honkc native execution.
  Four additional runtime probes agree across both pre-fix and updated
  compilers and the reference interpreter: conversion to plain integers,
  aggregate construction and effect values retained inside their pool region.
* **Sanitizers**: at `c035733b`, the inline local-pool case emitted by both
  compilers matched its output and successful exit under ASan/UBSan without reported
  sanitizer errors. Alternate stacks and unwinding are not fully supported by
  ASan; the cached honkc runtime
  was not instrumented. This is focused evidence, not complete memory-safety
  coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,815,505 bytes, SHA-256
  `cd574dde863991f4794d44437052c63c1e05de107c33244d6ffdb1070ba29bd8`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 62.77 seconds;
  honkc took 91.04 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
