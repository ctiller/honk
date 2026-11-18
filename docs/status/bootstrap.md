# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, `honk0` has 128
measured acceptance failures and `honkc` has 133. Neither compiler has
completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` at `28a4df53` on corpus `8b7b005b`
  has 128 known failures and no unlisted failures. Nine cases added through
  `0d2bbb24`, plus three imported helpers, pass in a focused delta. Proof-only
  rejections are admitted after earlier phases; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` at `e403710b` on corpus `0d2bbb24`
  reports 73 known and 60 unlisted failures, unchanged by the summary repair;
  the gate fails. An isolated run verifies all 41 tool cases, closing five
  obligation-summary failures. The full runner discards tool verdicts and
  skips stale-baseline checks when other unlisted failures exist, so tool
  cases were checked separately with `PWD` set to the working directory.
  Without `PWD`, standard-library discovery adds tool failures, and an
  absolute `--stdlib` path adds a duplicate-prelude failure.
* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` passed at `28a4df53` on corpus `8b7b005b`, including
  native strict C99 acceptance, in 339.15 seconds on one CPU. Rust and
  standard-library sources are unchanged by the summary repair. Twelve
  focused strict C99 ASan/UBSan runs passed for the preceding name repair;
  its cached `honkc` runtime object was not fully sanitizer-instrumented.
* **Bootstrap chain**: strict native C99 compilation passes. Successive
  self-hosted stages emit byte-identical C: 35,338,295 bytes, SHA-256
  `fc5887d414e1aefd2c2431862284d68ff92d172f21f859aecf127cbaaea9a220`.
* **Reference interpreter**: `honki/driver/main.honk` at `0d2bbb24` compiles
  through the repaired `honkc` and strict native C99. Interpreter acceptance
  was not remeasured here. The last recorded full result, at `8322dc30`, had 705
  known failures (145 not defined yet) and 181 unlisted failures.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the current compiler binary was built at `-O0`; native
  acceptance batches use `-O1`. The full `honkc` run took 63.83 seconds on
  one CPU. These are correctness-run timings, not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
