# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `ad7dc5b6` is 156 failures in `honk0` and 163 in
`honkc`, two fewer in each than at `6f9058cd`, with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the unchanged 4944-file corpus
  records 156 remaining failures and two stale baseline entries, removed
  in `ea01ce0f`. Strict native acceptance passes in the workspace gate at
  `ea01ce0f`. All 30 supported tool cases pass in isolation. Proof-only
  rejections are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 104 known and 59 unlisted
  failures; the gate fails. Its two closed cases match honk0's. All 42
  tool cases pass in isolation; the full runner discards their verdicts
  when other unlisted native failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `ea01ce0f` compiles
  through honkc and strict native C99. Emission took 210.49 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `ea01ce0f`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 186.54 seconds on one CPU.
* **Focused acceptance**: eight cases covering nested assignments, handler
  exits, and unused-function checking pass in honk0 JIT/native and honkc
  native execution.
* **Sanitizers**: three nested-assignment, handler-resume, and unused-function
  programs emitted by both compilers produce their expected output and exit under
  ASan/UBSan without reported errors. Alternate stacks and their unwinding
  remain unsupported by ASan; the cached honkc runtime was not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,528,629 bytes, SHA-256
  `fa10a9225ca2ba4f53a488eb6b690dae6d8747fa3e598ad293211722e7121077`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 35.32 seconds;
  honkc took 93.66 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
