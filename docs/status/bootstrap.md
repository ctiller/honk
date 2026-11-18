# Bootstrap status

Serial compiler checks at `5ee61c30` on Linux x86_64 with Rust/Cargo 1.97.1, Git 2.51.0
and GCC 15.2.0. Acceptance remains incomplete: 152 failures in `honk0` and
156 in `honkc`. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `5ee61c30`, including native strict
  C99 acceptance and the standalone C gate.
* **Bootstrap acceptance**: `honk0 test` verifies 4,518 files, matches
  2,452 rejection tests, executes 1,563 programs and runs 29 tool cases:
  152 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases under admission; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 27 known failures and
  129 unlisted failures (156 failures in total). It runs programs through the native C toolchain.
  The acceptance gate is not green.
* **Reference interpreter**: `honki/driver/main.honk` builds with the
  self-built compiler. At `8322dc30`, `honki test --failing` reports 3,164 passed,
  705 known failures (145 not defined yet), 181 unlisted failures and
  no listed-but-passing cases. The acceptance gate is not green.
* **Bootstrap chain**: `honk0` builds `honkc`; self-built compilers build
  the next compiler and `honki`. At `5ee61c30`, successive self-built compilers'
  `build honkc/main.honk -o <output>.c` outputs are byte-identical:
  35,248,283 bytes, SHA-256
  `9c1985d973ff7fe5284bddb5c7e263d5911ae2f4cda31718fc88dd67fa30b5d1`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. The open
  [reference annotation defect](../findings/honki-ignores-abortfree.md)
  prevents a claim of agreement on `abortfree`.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
