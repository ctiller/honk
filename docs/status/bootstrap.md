# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `851ec0ec` is 161 failures in `honk0` and 168 in
`honkc`. Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the 4942-file corpus at
  `851ec0ec` reports 161 known failures, no unlisted failures, and no stale
  baseline entries. Strict native acceptance passes in the workspace gate.
  All 30 supported tool cases pass in isolation. Proof-only rejections
  are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `851ec0ec` reports 109 known
  and 59 unlisted failures; the gate fails. Both compilers close
  `local_let_named_constant.honk` without new failures on the same corpus.
  All 42 honkc tool cases pass in isolation; the full runner discards their
  verdicts when other unlisted native failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `851ec0ec` compiles
  through honkc and strict native C99. Emission took 141.16 seconds and
  peaked at 3.09 GiB. Two typed local constant probes fail as recorded in
  [the finding](../findings/honki-typed-local-constant-values.md).
  Interpreter acceptance was not remeasured. The last recorded full result,
  at `8322dc30`, had 705 known failures (145 not defined yet) and 181 unlisted
  failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `851ec0ec`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 215.64 seconds on one CPU.
* **Sanitizers**: four focused constant and scoping programs emitted by
  both compilers at `851ec0ec` produced their expected output and exit under
  ASan/UBSan without reported errors. Alternate stacks and their unwinding
  remain unsupported by ASan; the cached honkc runtime was not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages at `851ec0ec` compile
  under strict C99 and emit identical C: 35,520,223 bytes, SHA-256
  `33cd6655260238f44055c259902b7d41c5d7a0e93de3ed4a677a3a518cd101e2`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 37.21 seconds;
  honkc took 66.66 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
