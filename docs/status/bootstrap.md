# Bootstrap status

On Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0, full acceptance
on the `8b7b005b` corpus reports 128 failures in `honk0` and 133 in
`honkc` at `28a4df53`. A separate tool run finds five more `honkc`
failures, for 138 measured failures. Both compilers close the local/type-name
collision case without new failures. Neither compiler has completed acceptance.
No Windows result is recorded.

* **Rust workspace**: formatting and clippy with warnings denied pass.
  `cargo test --workspace` passes at `28a4df53` against the `8b7b005b`
  corpus, including native strict C99 acceptance and the standalone C
  gate, in 339.15 seconds on one CPU.
  Twelve focused strict C99 ASan/UBSan runs pass; the cached `honkc`
  runtime object is not fully sanitizer-instrumented.
* **Bootstrap acceptance**: `honk0 test` has 128 known failures and no
  unlisted failures; the resolved baseline entry is removed.
  The measured run took 57.48 seconds on one CPU. Proof-only rejections
  are skipped after earlier phases under admission; this is not proof
  verification.
* **Self-hosted acceptance**: `honkc test` reports 73 known failures and
  60 unlisted failures, 133 in total, in 88.68 seconds on one CPU.
  The gate fails. This compiler binary was built at `-O0`; its native
  acceptance batches use `-O1`. These are correctness-run timings,
  not release-performance measurements. With `PWD` absent, passing an
  absolute `--stdlib` path adds a duplicate-prelude failure.
* **Tool cases**: with other unlisted failures present, the `honkc` runner
  discards tool verdicts and skips stale-baseline checking. An isolated
  run at `051313c9`, with `PWD` set to its working directory, finds five
  additional failures, unchanged by the repair: obligation summaries omit
  `checked_fuzz`. Without `PWD`, standard-library lookup causes more tool
  failures. The full-run count above excludes these tool failures.
* **Added cases**: the nine cases added through `0d2bbb24`, plus three
  imported helpers, were checked separately with both main and repaired
  compilers. All nine pass in both implementations, before and after
  the repair. This is a focused delta, not a full acceptance run at that
  head.
* **Reference interpreter**: `honki/driver/main.honk` at `0d2bbb24`
  compiles through the repaired `honkc` and a separate strict C99 native
  compilation. Interpreter acceptance was not remeasured here. The last
  recorded full result, at `8322dc30`, had 705 known failures (145 not
  defined yet) and 181 unlisted failures.
* **Bootstrap chain**: `honk0` emits the compiler C in 76.43 seconds at
  a measured peak of 4.39 GiB; strict native compilation passes.
  Successive self-hosted stages emit byte-identical C: 35,336,746 bytes,
  SHA-256 `ff3bd138b8961f519c25a236fe0a39de7416a24f7746e677948da7cc141320aa`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
