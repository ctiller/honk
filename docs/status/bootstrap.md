# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, `honk0` has 126
measured acceptance failures and `honkc` has 131. Neither compiler has
completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `a96d2b7d` on corpus `c019476b`
  has 126 known failures and no unlisted failures, closing
  `generic_variant_positional_payload` and `fixed_enum_varint_param`.
  The generic case's stale baseline entry is removed. Proof-only rejections
  are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `546fc4d5` on the same corpus
  reports 71 known and 60 unlisted failures, closing the same two cases;
  the gate still fails. Their stale baseline entries are removed.
  All 41 tool cases pass in isolation; the full runner discards their
  verdicts when other unlisted native failures exist. Focused contextual
  inference, evaluation-order and non-first-variant checks pass in both compilers.
* **Upstream additions**: both new cases at `1c87898d` pass before and after
  the repair, including honk0 JIT and native C. The compiler and library
  sources are unchanged by that upstream update.
* **Rust workspace**: formatting and clippy with warnings denied pass at
  `a96d2b7d`; its Rust sources are identical at `546fc4d5`.
  `cargo test --workspace` passes at `546fc4d5`, including strict native C99
  acceptance, in 329.58 seconds on one CPU. Four focused
  ASan/UBSan runs pass; the cached honkc runtime was not fully instrumented.
* **Bootstrap chain**: strict native C99 compilation passes. Successive
  self-hosted stages emit byte-identical C: 35,380,537 bytes, SHA-256
  `ea1c833583e8fd1f7a409a7b4e570e7ad579e4ea93571c003df590b7e3c8a289`.
* **Reference interpreter**: `honki/driver/main.honk` at `1c87898d` compiles
  through the repaired honkc and strict native C99. Interpreter acceptance
  was not remeasured here. The last recorded full result, at `8322dc30`,
  had 705 known failures (145 not defined yet) and 181 unlisted failures.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: honkc was built at `-O0`; its native acceptance batches
  use `-O1`. Full candidate runs took 46.45 seconds for honk0
  and 80.96 seconds for honkc on one CPU. These are correctness-run
  timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
