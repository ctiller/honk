# Bootstrap status

Serial acceptance checks at `831aae9b` on Linux x86_64 with Rust/Cargo 1.97.1,
Git 2.51.0 and GCC 15.2.0. Acceptance remains incomplete: 122 failures in
`honk0` and 125 in `honkc`. Compiler and standard-library sources
are unchanged from the compiler checks at `5cd7dad1`. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass at `68318cf0`, including native strict
  C99 acceptance and the standalone C gate.
* **Bootstrap acceptance**: `honk0 test` verifies 4,591 files, matches
  2,531 rejection tests, executes 1,586 programs and runs 29 tool cases:
  122 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases under admission; this is not proof verification.
* **Self-hosted acceptance**: `honkc test` reports 65 known failures and
  60 unlisted failures (125 failures in total). It runs programs through the native C toolchain.
  The acceptance gate is not green. With `PWD` absent, passing an absolute
  `--stdlib` path adds a prelude failure: it is loaded twice.
* **Reference interpreter**: `honki/driver/main.honk` at `831aae9b` compiles
  via `honkc`-emitted C and a separate strict C99 native compilation.
  At `8322dc30`, `honki test --failing` reports 3,164 passed,
  705 known failures (145 not defined yet), 181 unlisted failures and
  no listed-but-passing cases. The acceptance gate is not green.
* **Bootstrap chain**: `honk0` builds `honkc`; self-built compilers build
  the next compiler and `honki`. At `5cd7dad1`, successive self-built compilers'
  `build honkc/main.honk -o <output>.c` outputs are byte-identical:
  35,308,878 bytes, SHA-256
  `83798139be5151b2ccc9a318f34d4d2e710424c696dd83e931121c7a7e44043c`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. The open
  [reference gap](../findings/honki-abortfree-unjudged-checks.md), which
  judges only bounds checks, prevents a claim of agreement on `abortfree`.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
