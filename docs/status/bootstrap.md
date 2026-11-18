# Bootstrap status

Serial acceptance checks at `b792ab2d` against the `4a9ee1f1` corpus on
Linux x86_64 with Rust/Cargo 1.97.1 and GCC 15.2.0. Acceptance remains
incomplete: 125 failures in `honk0` and 129 in `honkc`, nine fewer in each
than the unchanged compilers on the same corpus, with no regressions.
No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `1843ade0` with identical compiler
  sources, including native strict C99 acceptance and the standalone C
  gate. That workspace run uses the earlier corpus; the acceptance
  counts here use `4a9ee1f1`. Twenty-six focused native ASan/UBSan runs
  pass; the cached `honkc` runtime object is not sanitizer-instrumented.
* **Bootstrap acceptance**: `honk0 test` verifies 4,644 files, matches
  2,555 rejection tests, executes 1,611 programs and runs 29 tool cases:
  125 known failures and no unlisted failures, in 52.66 seconds on one
  CPU. Proof-only rejections are skipped after earlier phases under
  admission; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 69 known failures and
  60 unlisted failures, 129 in total, in 117.87 seconds on one CPU.
  It runs programs through the native C toolchain. The acceptance gate
  is not green. With `PWD` absent, passing an absolute `--stdlib` path
  adds a prelude failure: it is loaded twice.
* **Reference interpreter**: `honki/driver/main.honk` at `4a9ee1f1`
  compiles via the repaired `honkc` and a separate strict C99 native
  compilation. No new interpreter acceptance run is recorded here.
  At `8322dc30`, `honki test --failing` reports 3,164 passed, 705 known
  failures (145 not defined yet), 181 unlisted failures and no stale
  baseline entries. The acceptance gate is not green.
* **Self-hosting**: successive self-built compilers at `1843ade0` emit
  byte-identical C for `honkc/main.honk`: 35,310,705 bytes, SHA-256
  `207e28797e35d1805d1a73a35cad6285d4902e229342a534798e3c3cedb4d8e9`.
  Current direct `honk0` bootstrap validation is incomplete.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
