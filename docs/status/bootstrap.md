# Bootstrap status

Results below use compiler sources at `979f0ad7` and acceptance corpus
`0610deae`, checked on Linux x86_64 with `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, and GCC 15.2.0. No Windows result is recorded.

* **Rust workspace**: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` pass, including the strict C99 gate.
* **Bootstrap acceptance**: `target/release/honk0 test` and
  `target/release/honk0 test --native` each verify 3,266 files, match 2,236
  rejection tests, execute 966 programs, and run 10 tool cases. Each has
  five known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases; ordinary runtime contracts still fail.
* **Self-hosted acceptance**: the optimized stage-2 compiler's `test`
  verifies 3,266 files, matches 2,245 rejection tests, executes 953
  programs, and runs 10 tool cases. It reports 31 known failures and no
  unlisted failures. The baseline at that revision records the exact failing
  set, including two native crashes, missing checks, and wrong results.
  Programs run through the native C toolchain; this runner has no JIT.
* **C bootstrap**: stage-2 and stage-3 emitted C are byte-identical
  (SHA-256 `6dbabf54b864788b8fb8a779e3aac5636e9329c980c87337fea7ac3cfa23bf77`).
  The compiler was built with GCC `-O1`; programs in the native suite use
  `-std=c99 -pedantic -Wall -Wextra -Werror`.
  This is a C fixed point, not a proof-artifact fixed point.
* **Proof implementation**: `honkc check` runs its internal proof checker
  by default, and `honkc obligations` reports evidence tiers. The new
  rejection cases expose unsound acceptance; runtime contract cases fail
  in both compilers. `crates/lean-kernel` contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records the remaining
implementation limits. The intended acceptance contract is in
[testing.md](../rules/testing.md).
