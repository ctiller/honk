# Bootstrap status

Results below use compiler sources and acceptance corpus at the commit
that records them, checked on Linux x86_64 with `rustc 1.97.1`,
`cargo 1.97.1`, `git 2.51.0`, and GCC 15.2.0. No Windows result is recorded.

* **Rust workspace**: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` pass, including the strict C99 gate.
* **Bootstrap acceptance**: `target/release/honk0 test` and
  `target/release/honk0 test --native` each verify 3,993 files, match 2,327
  rejection tests, execute 1,325 programs, and run 18 tool cases. Each has
  26 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases; ordinary runtime contracts still fail.
* **Self-hosted acceptance**: the optimized stage-2 compiler's `test`
  verifies 3,993 files, matches 2,570 rejection tests, executes 1,301
  programs, and runs 27 tool cases. It reports 53 known failures and no
  unlisted failures; the baseline at that revision records the exact
  failing set.
  Programs run through the native C toolchain; this runner has no JIT.
* **C bootstrap**: stage-2 and stage-3 emitted C are byte-identical
  (SHA-256 `4d32beb733d53d6cb76aa6e0490ea29837a4b6550b0c42c7f36c54de4af1418a`).
  The compiler was built with GCC `-O1`; programs in the native suite use
  `-std=c99 -pedantic -Wall -Wextra -Werror`.
  This is a C fixed point, not a proof-artifact fixed point.
  `honkc build -o x.c` writes the C as one unit, which is what the fixed
  point compares. A native `honkc build` of a program over 4 MB of C splits
  it into a unit per source file (`honkc/driver/stage_split.honk`), each
  object cached by its unit's text and the misses compiled in parallel;
  `HONK_CC_SPLIT=0` builds one unit instead.
* **Compile time**: the stage-2 compiler takes 8.0 s and 2.1 GB for
  `honkc check honkc/main.honk` (typecheck 5.5 s, proofs 0.8 s, bce
  1.0 s), 9.9 s for `honkc build` to C, and 12.8 s to a native binary.
* **Proof implementation**: `honkc check` runs its internal proof checker
  by default, and `honkc obligations` reports evidence tiers. The new
  rejection cases expose unsound acceptance; runtime contract cases fail
  in both compilers. `crates/lean-kernel` contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records the remaining
implementation limits, and [coverage status](coverage.md) what the
acceptance suite reaches of each compiler. The intended acceptance
contract is in [testing.md](../rules/testing.md).
