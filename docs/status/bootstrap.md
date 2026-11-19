# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog at `2c2bf4d8` is 155 failures in `honk0` and 162 in
`honkc`, one fewer in each than at `6a0a1c3c`, with no new failures.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the unchanged 4944-file corpus
  records 155 remaining failures and one stale baseline entry, removed
  in `d462a635`. Strict native acceptance passes in the workspace gate at
  `d462a635`. All 30 supported tool cases pass in isolation. Proof-only
  rejections are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 104 known and 58 unlisted
  failures; the gate fails. Its closed case matches honk0's. All 42
  tool cases pass in isolation; the full runner discards their verdicts
  when other unlisted native failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `d462a635` compiles
  through honkc and strict native C99. Emission took 167.85 seconds and
  peaked at 3.09 GiB. Interpreter acceptance was not remeasured. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not defined
  yet) and 181 unlisted failures. Two typed local constant cases fail as
  recorded in [the finding](../findings/honki-typed-local-constant-values.md).
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `d462a635`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 295.23 seconds on one CPU.
* **Focused acceptance**: four cases covering block arity, explicit parameters,
  and nested function-value captures pass in honk0 JIT/native and honkc
  native execution.
* **Sanitizers**: the zero-argument and explicit-parameter block program
  emitted by both compilers produces its expected output and exit under
  ASan/UBSan without reported errors. Alternate stacks and their unwinding
  remain unsupported by ASan; the cached honkc runtime was not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages compile under strict
  C99 and emit identical C: 35,527,128 bytes, SHA-256
  `899f0daa090e2176b53a8599073f9aac85a69666b7836e74ba9919f691ff0e02`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 54.16 seconds;
  honkc took 79.18 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state and host contention
  differ between runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
