# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `7f7688aa` is 131 failures in `honk0` and 139 in
`honkc` (138 language cases plus one tool-oracle defect), five fewer
in each than the pre-fix binaries on this same refreshed corpus
(136 and 144), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4952-file corpus
  records 131 remaining failures, no unlisted failures, and five stale
  baseline entries, removed before the workspace gate. Strict native acceptance
  passes against the reduced baseline in the workspace gate. All 30 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 110 known and 28 unlisted
  failures; the gate fails. The five inline-handler pool cases now pass.
  Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 138 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `18b98286` compiles
  through honkc and strict native C99. Emission took 296.69 seconds and
  peaked at 4.58 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `18b98286`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 255.56 seconds on one CPU.
* **Focused acceptance**: seven existing cases covering inline pools,
  shadowing, wrong-pool references in nested functions and block literals,
  root-component pools and named slot-pool frees pass in honk0 JIT/native
  and honkc native execution.
* **Sanitizers**: the inline local-pool case emitted by both compilers matches
  its output and successful exit under ASan/UBSan without reported
  sanitizer errors. Alternate stacks and unwinding are not fully supported by
  ASan; the cached honkc runtime
  was not instrumented. This is focused evidence, not complete memory-safety
  coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,767,519 bytes, SHA-256
  `ca61f7c71ec44c86bf94f358b78f9323fe4dbef11db640b9b2b7cb6b4c6625a1`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 47.24 seconds;
  honkc took 70.22 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
