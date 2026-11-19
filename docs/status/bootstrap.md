# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `9f1d9068` is 154 failures in `honk0` and 161 in
`honkc`, one fewer in each than at `9cf7f699`, with no new failures.
The closed case is a diagnostic mismatch; its input was already rejected.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the unchanged 4944-file corpus
  records 154 remaining failures and one stale baseline entry, removed
  in `610cd0ee`. Strict native acceptance passes against the reduced
  baseline in the workspace gate. All 30 supported tool cases pass in
  isolation. Proof-only rejections are admitted after earlier phases;
  this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 103 known and 58 unlisted
  failures; the gate fails. Its closed case and removed stale baseline
  entry match honk0's. All 42 tool cases pass in isolation; the full runner
  discards their verdicts when other unlisted native failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `610cd0ee` compiles
  through honkc and strict native C99. Emission took 184.55 seconds and
  peaked at 3.10 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `610cd0ee`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 179.53 seconds on one CPU.
* **Focused acceptance**: the free-array-member rejection and its valid
  array counterpart pass in honk0 JIT/native and honkc native execution.
* **Sanitizers**: the block-parameter program emitted by both compilers at
  `d462a635` produced its expected output and exit under ASan/UBSan without
  reported errors. Sanitizers were not rerun for this diagnostic change.
  Alternate stacks and their unwinding remain unsupported by ASan; the cached
  honkc runtime was not fully instrumented. These runs do not establish
  complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,530,125 bytes, SHA-256
  `8199be2b0c8a2fa915132d208cdbe319883fb17acf57afeb8a7921028924f458`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 38.34 seconds;
  honkc took 63.58 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
