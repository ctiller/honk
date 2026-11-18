# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, full acceptance
on the `7f495f56` corpus reports 129 failures in `honk0` and 133 in
`honkc` at `f242c86d`. Both close three captured-field assignment cases
without new failures. Neither compiler has completed acceptance.
No Windows result is recorded.

* **Rust workspace**: formatting and clippy with warnings denied pass.
  `cargo test --workspace` passes at `f242c86d` against the `7f495f56`
  corpus, including native strict C99 acceptance and the standalone C
  gate, in 318.45 seconds on one CPU.
  Twelve focused strict C99 ASan/UBSan runs pass; the cached `honkc`
  runtime object is not fully sanitizer-instrumented.
* **Bootstrap acceptance**: `honk0 test` has 129 known failures and no
  unlisted failures; the three resolved baseline entries are removed.
  The measured run took 37.15 seconds on one CPU. Proof-only rejections
  are skipped after earlier phases under admission; this is not proof
  verification.
* **Self-hosted acceptance**: `honkc test` reports 73 known failures and
  60 unlisted failures, 133 in total, in 147.96 seconds on one CPU.
  The gate fails. This compiler binary was built at `-O0`; its native
  acceptance batches use `-O1`. These are correctness-run timings,
  not release-performance measurements. With `PWD` absent, passing an
  absolute `--stdlib` path adds a duplicate-prelude failure.
* **Added cases**: the 15 cases added through `54702575`, plus two
  imported helpers, were checked separately with both main and repaired
  compilers. `honk0` passes 14 and admits one proof-only rejection;
  `honkc` passes 14 and retains one newly listed proof failure. Neither
  comparison introduces a regression. This is a focused delta, not a
  full acceptance run at that head.
* **Reference interpreter**: `honki/driver/main.honk` at `54702575`
  compiles through the repaired `honkc` and a separate strict C99 native
  compilation. Interpreter acceptance was not remeasured here. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not
  defined yet) and 181 unlisted failures.
* **Bootstrap chain**: `honk0` emits the compiler C in 53.01 seconds at
  a measured peak of 4.39 GiB; strict native compilation passes.
  Successive self-hosted stages emit byte-identical C: 35,321,826 bytes,
  SHA-256 `033bcea64c898f308d6fcf111546763161e33e5b21df09a4763112c334a497c2`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
