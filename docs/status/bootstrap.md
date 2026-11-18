# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog is 137 failures in `honk0` and 142 in `honkc`.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `f48a40b1` on the same corpus
  reports 137 known failures, no unlisted failures, and one repaired case
  since its predecessor. The repaired baseline entry was removed at
  `6b6e9490`; its strict native acceptance gate passes. All 29 supported
  tool cases pass in isolation. Proof-only rejections are admitted after
  earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `f48a40b1` on the same corpus
  reports 82 known and 60 unlisted failures; the gate fails. The comparison
  closes initializer ordering and the upstream string-escaping failure
  without adding failures. All 41 tool cases pass in isolation; the full
  runner discards their verdicts when other unlisted native failures exist.
* **Upstream additions**: the six cases added after `6913a549` through
  `f3813afe` pass in both compilers, including JIT and native honk0.
  `9cd8139d` adds no further language cases; the measured totals remain
  137 and 142.
* **Reference interpreter**: `honki/driver/main.honk` at `9cd8139d` compiles
  through the repaired honkc and strict native C99. Emission took 179.34
  seconds and peaked at 3.78 GiB. Interpreter acceptance was not remeasured.
  The last recorded full result, at `8322dc30`, had 705 known failures
  (145 not defined yet) and 181 unlisted failures.
* **Rust workspace**: formatting and clippy with warnings denied pass at
  `f48a40b1`; `cargo test --workspace` passes after baseline removal at
  `6b6e9490`, including strict native C99 acceptance. The workspace run
  took 197.17 seconds on one CPU.
* **Sanitizers**: four focused ASan/UBSan runs produce the expected outputs
  and exits without reported errors. ASan warns that alternate stacks and
  their unwinding are unsupported; the cached honkc runtime is not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages at `6b6e9490` compile
  under strict C99 and emit identical C: 35,390,160 bytes, SHA-256
  `7ff66e6edffb9c3a9b893e866adfb2c52f3fdcb8c183d2793bc27de9b892bd50`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 acceptance run took 36.33 seconds;
  honkc took 222.43 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
