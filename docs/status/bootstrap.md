# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, `honk0` has 127
measured acceptance failures and `honkc` has 132. Neither compiler has
completed acceptance. No Windows result is recorded.

* **Bootstrap acceptance**: `honk0 test` with Rust source `de7c5cbb` on corpus
  `971e2287` has 127 known failures and no unlisted failures, closing
  `init_order_variable_fields`. Its stale baseline entry is removed. Both
  storage cases added through `6c4495d3` pass in a focused before/after delta.
  Proof-only rejections are admitted after earlier phases; this is not proof
  verification.
* **Self-hosted acceptance**: `honkc test` at `c75c9462` on corpus `971e2287`
  reports 72 known and 60 unlisted failures, closing the same initializer
  case; the gate still fails. Both new storage cases pass. An isolated run
  verifies all 41 tool cases. The full runner discards tool verdicts and
  skips stale-baseline checks when other unlisted failures exist, so tool
  cases were checked separately with `PWD` set to the working directory.
  Without `PWD`, standard-library discovery adds tool failures, and an
  absolute `--stdlib` path adds a duplicate-prelude failure.
* **Rust workspace**: formatting and clippy with warnings denied pass at
  `de7c5cbb`; Rust and standard-library sources are identical at `c75c9462`.
  `cargo test --workspace` passes at `c75c9462`, including native strict C99
  acceptance, in 323.67 seconds on one CPU.
  Six focused strict C99 ASan/UBSan runs pass; the cached `honkc` runtime
  object was not fully sanitizer-instrumented.
* **Bootstrap chain**: strict native C99 compilation passes. Successive
  self-hosted stages emit byte-identical C: 35,344,782 bytes, SHA-256
  `87cdbfa1958b0231c3c494a8d342a1632f169a40603b2f3725a52ca19b8f8726`.
* **Reference interpreter**: `honki/driver/main.honk` at `6c4495d3` compiles
  through the repaired `honkc` and strict native C99.
  Interpreter acceptance was not remeasured here. The last recorded full
  result, at `8322dc30`, had 705 known failures (145 not defined yet) and
  181 unlisted failures.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but its labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. Obligation records
  have no combined `checked_fuzz` tier; the summary includes its zero bucket.
* **Performance**: the `honkc` binary was built at `-O0`; its native
  acceptance batches use `-O1`. Full runs took 37.48 seconds for `honk0` and
  61.50 seconds for `honkc` on one CPU. These are correctness-run timings,
  not release benchmarks.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
