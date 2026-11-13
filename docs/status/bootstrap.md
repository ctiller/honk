# Bootstrap status

Results below use compiler sources and acceptance corpus at the commit
that records them, checked on Linux x86_64 with `rustc 1.97.1`,
`cargo 1.97.1`, `git 2.51.0`, and GCC 15.2.0. No Windows result is recorded.

* **Rust workspace**: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` pass, including the strict C99 gate.
* **Bootstrap acceptance**: `target/release/honk0 test` and
  `target/release/honk0 test --native` each verify 4,179 files, match 2,398
  rejection tests, execute 1,413 programs, and run 22 tool cases. Each has
  26 known failures and no unlisted failures. Proof-only rejections are
  skipped after earlier phases; ordinary runtime contracts still fail.
* **Self-hosted acceptance**: the optimized stage-2 compiler's `test`
  verifies 4,179 files, matches 2,655 rejection tests, executes 1,388
  programs, and runs 34 tool cases. It reports 56 known failures and no
  unlisted failures; the baseline at that revision records the exact
  failing set.
  Programs run through the native C toolchain; this runner has no JIT.
* **Reference interpreter**: `honki` builds with the stage-2 compiler only
  under `--admit`: its demands' bare `ensures` (as at
  `honki/demand/ast.honk:207`) are past the prover. Its `test` passes 1,184
  cases with 2,653 known failures and no unlisted failures.
* **C bootstrap**: stage-2 and stage-3 emitted C are byte-identical
  (SHA-256 `4a7184d72c78965c273311f6003c396ee994499b4a6cf11f5829a87a2c413d70`).
  The compiler was built with GCC `-O1`; programs in the native suite use
  `-std=c99 -pedantic -Wall -Wextra -Werror`.
  This is a C fixed point, not a proof-artifact fixed point.
  `honkc build -o x.c` writes the C as one unit, which is what the fixed
  point compares. A native `honkc build` of a program over 4 MB of C splits
  it into a unit per source file (`honkc/driver/stage_split.honk`), each
  object cached by its unit's text and the misses compiled in parallel;
  `HONK_CC_SPLIT=0` builds one unit instead.
* **Compile time**: the stage-2 compiler takes 5.0 s and 1.6 GB for
  `honkc check honkc/main.honk` (typecheck 3.0 s, bce 0.7 s, proofs
  0.05 s), 6.3 s for `honkc build` to C, and 17 s to a native binary from
  an empty object cache (8.6 s when the C is unchanged).
* **Proof implementation**: `honkc check` runs its internal proof checker
  by default, and `honkc obligations` reports evidence tiers. The new
  rejection cases expose unsound acceptance; runtime contract cases fail
  in both compilers. `crates/lean-kernel` contains only the `Level` enum.

[Architecture status](architecture-and-direction.md) records the remaining
implementation limits, and [coverage status](coverage.md) what the
acceptance suite reaches of each compiler. The intended acceptance
contract is in [testing.md](../rules/testing.md).
