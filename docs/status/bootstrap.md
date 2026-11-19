# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog is 131 failures in `honk0` and 137 in `honkc`.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `0f58cae2` reports 131 known
  failures, no unlisted failures, and no stale baseline entries. Eight
  failures closed against `5a72f820` on the same corpus. The full native
  acceptance gate passes with those known failures; all 29 supported tool
  cases pass in isolation. Proof-only rejections are admitted after earlier
  phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `0f58cae2` reports 77 known
  and 60 unlisted failures; the gate fails. Seven failures closed against
  `5a72f820`, with no new failures. All 41 tool cases pass in isolation;
  the full runner discards their verdicts when other unlisted native
  failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `5a72f820` compiles
  through honkc at `0f58cae2` and strict native C99. Emission took
  148.67 seconds and peaked at 2.98 GiB. Interpreter acceptance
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
* **Bootstrap chain**: successive self-hosted stages at `0f58cae2` compile
  under strict C99 and emit identical C: 35,408,094 bytes, SHA-256
  `6380cdf15d24b7ad8baee773119f69eb8040a5cf20f414fc11ca4a8d34fec4fb`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 JIT acceptance run took 45.01 seconds;
  honkc took 98.49 seconds. Both used one CPU, with honkc built at `-O0`
  and its native acceptance batches at `-O1`. Cache state differs between
  runs; these are correctness timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
