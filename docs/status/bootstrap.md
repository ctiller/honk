# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, the measured
acceptance backlog is 137 failures in `honk0` and 142 in `honkc`.
Neither compiler has completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` and `honk0 test --native` at
  `6aa21198` report 137 known failures, no unlisted failures, and no stale
  baseline entries. The comparison with `a7f98c2b` on the same corpus
  adds no failures. All 29 supported tool cases pass in isolation.
  Proof-only rejections are admitted after earlier phases; this is not
  proof verification.
* **Self-hosted acceptance**: `honkc test` at `6aa21198` reports 82 known
  and 60 unlisted failures; the gate fails. The comparison with `a7f98c2b`
  on the same corpus adds no failures. All 41 tool cases pass in isolation;
  the full runner discards their verdicts when other unlisted native
  failures exist.
* **Reference interpreter**: `honki/driver/main.honk` at `9cd8139d` compiles
  through honkc at `6aa21198` and strict native C99. Emission took
  185.76 seconds and peaked at 3.78 GiB. Interpreter acceptance
  was not remeasured. The last recorded full result, at `8322dc30`, had
  705 known failures (145 not defined yet) and 181 unlisted failures.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `6aa21198`, including strict native C99
  acceptance and the generated-program batch-linking regression check.
  The workspace run took 77.22 seconds on one CPU.
* **Sanitizers**: the four focused ASan/UBSan runs recorded for `f48a40b1`
  produced the expected outputs and exits without reported errors. ASan
  warned that alternate stacks and their unwinding are unsupported; the
  cached honkc runtime was not fully instrumented. These runs do not
  establish complete memory-safety coverage.
* **Bootstrap chain**: successive self-hosted stages at `6aa21198` compile
  under strict C99 and emit identical C: 35,390,849 bytes, SHA-256
  `5e08bf40625fa41b3094a68fb3c58f9be3820345eb14ee94e3303b2bfd7df056`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the latest honk0 acceptance run took 38.59 seconds;
  its warmed native run took 30.31 seconds. Honkc took 64.65 seconds.
  Both used one CPU, with honkc built at `-O0` and its native acceptance
  batches at `-O1`. Cache state differs between runs; these are correctness
  timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
