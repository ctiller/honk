# Bootstrap status

Checked on Linux x86_64 with Rust/Cargo 1.97.1, Git 2.51.0 and GCC 15.2.0.
Compiler sources are at `9304c8f0`; the reference constant recognizer is at
`86c068bc`. No Windows result is recorded.

* **Rust workspace**: formatting, clippy with warnings denied, and
  `cargo test --workspace` pass, including native strict C99 acceptance
  and the standalone C gate. The new nonfinite expansion acceptance case
  also passes the full JIT and native gates.
* **Bootstrap acceptance**: the full measurement at `9304c8f0` verifies
  4,387 files, matches 2,347 rejection tests, executes 1,435 programs and
  runs 28 tool cases: 258 known failures and no unlisted failures.
  Proof-only rejections are skipped after earlier phases under admission;
  this is not proof verification.
* **Self-hosted acceptance**: the full measurement at `9304c8f0` reports
  29 known failures and 238 unlisted failures. It runs programs through
  the native C toolchain. The acceptance gate is not green. The subsequent
  nonfinite expansion case also passes native execution.
* **Reference interpreter**: `honki/driver/main.honk` builds with the
  self-built compiler. `honki test --failing` at `86c068bc`, including the
  new nonfinite expansion case, reports 3,159 passed, 705 known failures
  (145 not defined yet), 175 unlisted failures and no listed-but-passing
  cases. The acceptance gate is not green.
* **Bootstrap chain**: `honk0` builds `honkc`; self-built compilers build
  the next compiler and `honki`. At compiler revision `9304c8f0`, successive
  self-built compilers' `build honkc/main.honk -o <output>.c` outputs are
  byte-identical: 33,682,891 bytes, SHA-256
  `9b5a09a4dd361b2f5d61febdc0c4b491db6d6b75d63a4eab445663ea1fc2202d`.
* **Proof implementation**: `honkc check` runs the internal proof checker,
  but compiler evidence labels do not establish Lean-kernel verification.
  `crates/lean-kernel` still contains only the `Level` enum. The open
  [reference annotation defect](../findings/honki-ignores-abortfree.md)
  prevents a claim of agreement on `abortfree`.

[Architecture status](architecture-and-direction.md) records implementation
limits, [coverage status](coverage.md) the older measured coverage, and
[testing.md](../rules/testing.md) the acceptance contract.
