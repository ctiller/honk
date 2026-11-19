# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `067babbf` is 129 failures in `honk0` and 137 in
`honkc` (136 language cases plus one tool-oracle defect), two fewer
in each than the pre-fix binaries on this same refreshed corpus
(131 and 139), with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the refreshed 4944-file corpus
  records 129 remaining failures, no unlisted failures, and two stale
  baseline entries, removed before the workspace gate. Strict native acceptance
  passes against the reduced baseline in the workspace gate. All 30 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 104 known and 32 unlisted
  failures; the gate fails. Its resolved global-variable baseline entry was
  removed after the focused case passed. Isolated tool checks pass 41 of 42 cases;
  [the remaining oracle names line 16 instead of the assertion at line 15](../findings/case-obligations-sorry-narrowing-position.md).
  The pre-fix binary has the same failure. The full runner discards tool
  verdicts when other unlisted native failures exist, so that defect is
  additional to the 136 language-case failures above.
* **Reference interpreter**: `honki/driver/main.honk` at `8d33535f` compiles
  through honkc and strict native C99. Emission took 168.78 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `8d33535f`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 231.54 seconds on one CPU.
* **Focused acceptance**: eight existing cases covering declaration rejection,
  missing initializers, local and global constants, atomics and `const for`
  pass in honk0 JIT/native and honkc native execution.
* **Sanitizers**: not rerun for this declaration grammar change. The pool-relative
  reference case emitted by both compilers at `9af04c25` matched its oracle
  under ASan/UBSan without reported errors. Alternate stacks and unwinding are
  not fully supported by ASan; the cached honkc runtime was not instrumented.
  These earlier runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,538,616 bytes, SHA-256
  `a3c1cd3d739700204bc1c2b380b7a57a1e8a24301b4fd2e0a125e1fa983778f9`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 51.55 seconds;
  honkc took 71.52 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
