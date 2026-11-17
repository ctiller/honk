# Bootstrap status

Compiler checks at `b35e808f` on Linux x86_64 with Rust/Cargo 1.97.1, Git 2.51.0
and GCC 15.2.0. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `b35e808f`, including native strict
  C99 acceptance and the standalone C gate.
* **Bootstrap acceptance**: `honk0 test` verifies 4,404 files, matches
  2,382 rejection tests, executes 1,491 programs and runs 29 tool cases:
  182 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases under admission; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 29 known failures and
  159 unlisted failures. It runs programs through the native C toolchain.
  The acceptance gate is not green.
* **Reference interpreter**: `honki/driver/main.honk` builds with the
  self-built compiler. At `8322dc30`, `honki test --failing` reports 3,164 passed,
  705 known failures (145 not defined yet), 181 unlisted failures and
  no listed-but-passing cases. The acceptance gate is not green.
* **Bootstrap chain**: `honk0` builds `honkc`; self-built compilers build
  the next compiler and `honki`. At `4c4ea0a1`, successive self-built compilers'
  `build honkc/main.honk -o <output>.c` outputs are byte-identical:
  34,976,944 bytes, SHA-256
  `a54be3facc0b930cfc0c358c8a4f2547ed19f2405b5e228491f999c25fe1de86`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. The open
  [reference annotation defect](../findings/honki-ignores-abortfree.md)
  prevents a claim of agreement on `abortfree`.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
