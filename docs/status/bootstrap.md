# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog is 131 failures in `honk0` and 137 in `honkc`.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` on the corpus at `7915498c`
  reports 131 known failures, no unlisted failures, and no stale baseline
  entries. Its Rust implementation is unchanged from `0f58cae2`, whose
  full native run reported no unlisted or stale baseline failures.
  All 29 supported tool cases pass in isolation. Proof-only rejections
  are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `ffa14a31` reports 77 known
  and 60 unlisted failures; the gate fails. Its exact failure set matches
  `108dff7c` on the same corpus. All 41 tool cases pass in isolation;
  the full runner discards their verdicts when other unlisted native
  failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `7915498c` compiles
  through honkc at `ffa14a31` and strict native C99. Emission took
  197.10 seconds and peaked at 2.98 GiB. Interpreter acceptance
  was not remeasured. The last recorded full result, at `8322dc30`, had
  705 known failures (145 not defined yet) and 181 unlisted failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `0f58cae2`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 192.49 seconds on one CPU.
* **Sanitizers**: the struct-literal reference-argument case emitted by
  both compilers at `0f58cae2` produced its expected output and exit under
  ASan/UBSan without reported errors. Alternate stacks and their unwinding
  remain unsupported by ASan; the cached honkc runtime was not fully
  instrumented. These runs do not establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages at `ffa14a31` compile
  under strict C99 and emit identical C: 35,417,669 bytes, SHA-256
  `1b3b75d7c316e7bfc42a2c280558575328026d08b0f1ebbe60a5534f9456f801`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 34.73 seconds;
  honkc took 67.74 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
