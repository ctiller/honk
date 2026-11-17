# Bootstrap status

Checked on Linux x86_64 with Rust/Cargo 1.97.1, Git 2.51.0 and GCC 15.2.0.
Compiler sources are at `4e1ea256`; the reference parser repairs are in
`3357042a`. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass, including native strict C99 acceptance
  and the standalone C gate.
* **Bootstrap acceptance**: `honk0 test` verifies 4,387 files, matches
  2,347 rejection tests, executes 1,434 programs and runs 28 tool cases.
  It reports 259 known failures and no unlisted failures. Native acceptance
  also passes its baseline gate. Proof-only rejections are skipped after
  earlier phases under admission; this is not proof verification.
* **Self-hosted acceptance**: the self-built compiler's `test` reports
  29 known failures and 239 unlisted failures. It runs programs through
  the native C toolchain. The acceptance gate is not green.
* **Reference interpreter**: `honki/driver/main.honk` builds with the
  self-built compiler. `honki test --failing` reports 3,157 passed,
  705 known failures (145 not defined yet), 176 unlisted failures and
  no listed-but-passing cases. That run took 58.11 seconds.
* **Bootstrap chain**: `honk0` builds `honkc`; that compiler checks its
  own source and builds the next compiler, which builds another compiler
  and `honki`. The latter builds took 13.35 and 17.64 seconds respectively.
  These are diagnostic wall times, not isolated benchmarks. A fresh
  C fixed-point comparison has not been run at this revision.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. The open
  [reference annotation defect](../findings/honki-ignores-abortfree.md)
  prevents a claim of agreement on `abortfree`.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
