# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog is 131 failures in `honk0` and 137 in `honkc`.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `0f58cae2` reports 131 known
  failures, no unlisted failures, and no stale baseline entries. Eight
  failures closed against `5a72f820` on the same corpus. The full native
  run reports no unlisted or stale baseline failures. All 29 supported
  tool cases pass in isolation. Proof-only rejections are admitted after earlier
  phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `108dff7c` reports 77 known
  and 60 unlisted failures; the gate fails. Its exact failure set matches
  `0f58cae2` on the same corpus. All 41 tool cases pass in isolation;
  the full runner discards their verdicts when other unlisted native
  failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `5a72f820` compiles
  through honkc at `108dff7c` and strict native C99. Emission took
  164.03 seconds and peaked at 2.98 GiB. Interpreter acceptance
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
* **Bootstrap chain**: successive self-hosted stages at `108dff7c` compile
  under strict C99 and emit identical C: 35,414,720 bytes, SHA-256
  `20014e057829c79df5b9703063bba6e1d2605dbf50743bcac8fdbaa09fee343b`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 45.01 seconds;
  honkc took 71.10 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
