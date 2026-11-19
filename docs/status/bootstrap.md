# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `f0547ef2` is 161 failures in `honk0` and 168 in
`honkc`. Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the 4944-file corpus at
  `146fc3d1` reports 161 known failures, no unlisted failures, and no stale
  baseline entries. Its Rust implementation is unchanged from `851ec0ec`;
  strict native acceptance passes in the workspace gate.
  All 30 supported tool cases pass in isolation. Proof-only rejections
  are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `f0547ef2` reports 109 known
  and 59 unlisted failures; the gate fails. Its exact failure set matches
  `146fc3d1` on the same corpus.
  All 42 honkc tool cases pass in isolation; the full runner discards their
  verdicts when other unlisted native failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `146fc3d1` compiles
  through honkc at `f0547ef2` and strict native C99. Emission took 140.75
  seconds and peaked at 3.09 GiB; its C is byte-identical to that emitted
  before the warning-storage change. Two typed local constant cases fail as recorded in
  [the finding](../findings/honki-typed-local-constant-values.md).
  Interpreter acceptance was not remeasured. The last recorded full result,
  at `8322dc30`, had 705 known failures (145 not defined yet) and 181 unlisted
  failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `851ec0ec`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  That workspace run took 215.64 seconds on one CPU. The workspace also
  passed on the reviewed tree landed as `146fc3d1`; Rust remains unchanged.
* **Sanitizers**: four focused constant and scoping programs emitted by
  both compilers at `851ec0ec` produced their expected output and exit under
  ASan/UBSan without reported errors. Alternate stacks and their unwinding
  remain unsupported by ASan; the cached honkc runtime was not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages at `f0547ef2` compile
  under strict C99 and emit identical C: 35,526,354 bytes, SHA-256
  `dcefbc33d51204fb5de00fe1f9192bbb75e8c1bd361adfbe5cc3ef9e59247aad`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 32.49 seconds;
  honkc took 60.11 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
