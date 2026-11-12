# Bootstrap status

Results below use compiler sources and acceptance corpus at `e6650e0d`,
checked on Linux x86_64 with `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, and GCC 15.2.0. No Windows result is recorded.

* **Rust workspace**: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` pass, including the strict C99 gate.
* **Bootstrap acceptance**: `target/release/honk0 test` and
  `target/release/honk0 test --native` each verify 3,993 files, match 2,327
  rejection tests, execute 1,325 programs, and run 18 tool cases. Each has
  26 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases; ordinary runtime contracts still fail.
* **Self-hosted acceptance**: the optimized stage-2 compiler's `test`
  verifies 3,993 files, matches 2,567 rejection tests, executes 1,301
  programs, and runs 27 tool cases. It reports 56 known failures and no
  unlisted failures; the baseline at that revision records the exact
  failing set.
  Programs run through the native C toolchain; this runner has no JIT.
* **C bootstrap**: stage-2 and stage-3 emitted C are byte-identical
  (SHA-256 `33e33dbd62d614b77bcb13b19bbef678f2de668e227ef09683004df6db86f542`).
  The compiler was built with GCC `-O1`; programs in the native suite use
  `-std=c99 -pedantic -Wall -Wextra -Werror`.
  This is a C fixed point, not a proof-artifact fixed point.
* **Compile time**: the stage-2 compiler takes 10.1 s and 4.0 GB for
  `honkc check honkc/main.honk`, 12.0 s for `honkc build` to C, and 15.3 s
  to a native binary (typecheck 5.7 s, proofs 2.2 s, bce 1.0 s).
* **Proof implementation**: `honkc check` runs its internal proof checker
  by default, and `honkc obligations` reports evidence tiers. The new
  rejection cases expose unsound acceptance; runtime contract cases fail
  in both compilers. `crates/lean-kernel` contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records the remaining
implementation limits. The intended acceptance contract is in
[testing.md](../rules/testing.md).
