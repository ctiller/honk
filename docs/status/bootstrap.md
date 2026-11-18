# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, `honk0` has 136
measured acceptance failures and `honkc` has 141. Neither compiler has
completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `ba91224e` on corpus `76f70cb1`
  reports 136 known failures, no unlisted failures, and no regressions against
  its predecessor. All 29 supported tool cases pass in isolation. Proof-only
  rejections are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `546fc4d5` on corpus `d7de7d28`
  reports 81 known and 60 unlisted failures; the gate fails. All 41 tool cases
  pass in isolation; the full runner discards their verdicts when other
  unlisted native failures exist. Self-hosted compiler and library sources
  are unchanged since that measurement.
* **Upstream additions**: the three storage cases added through `779dd274`
  pass with both old and new honk0 through JIT and native C, and with the
  unchanged honkc. The measured failure totals remain 136 and 141.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `ba91224e`, including strict native C99
  acceptance. The workspace run took 271.74 seconds on one CPU.
  The preceding compiler repair passed four focused ASan/UBSan runs;
  its cached honkc runtime was not fully instrumented.
* **Diagnostic recovery**: building the invalid honkc source at `a96d2b7d`
  now returns its unknown-function diagnostic without an output artifact in
  90.25 seconds, peaking at 4.17 GiB under a 6 GiB cap. The predecessor
  exhausted that cap during recovery. Focused `check`, `build`, `run`, and
  parse-only comparisons preserve diagnostics and warning ordering.
* **Bootstrap chain**: the repaired honk0 emits byte-identical honkc C to
  its predecessor. The last strict C99 self-hosting check at `546fc4d5`
  produced identical successive stages: 35,380,537 bytes, SHA-256
  `ea1c833583e8fd1f7a409a7b4e570e7ad579e4ea93571c003df590b7e3c8a289`.
* **Reference interpreter**: `honki/driver/main.honk` at `779dd274` compiles
  through honkc and strict native C99. Interpreter acceptance was not
  remeasured here. The last recorded full result, at `8322dc30`, had 705
  known failures (145 not defined yet) and 181 unlisted failures.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 acceptance run took 39.60 seconds;
  the recorded honkc run took 94.49 seconds. Both used one CPU, with honkc
  built at `-O0` and its native acceptance batches at `-O1`. Cache state
  differs between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
