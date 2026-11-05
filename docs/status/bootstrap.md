# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~11 s, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,613 suite roots (`tests/` + `stdlib/`) in ~5 s through
  the in-process `libtcc` JIT: 1,913 rejection tests matched and 671 programs
  run against their oracles; every `spec` entry resolves to a heading.
* **`honk0 test --native`**: the same 671 programs through emitted C99 compiled
  with `-std=c99 -pedantic -Wall -Wextra -Werror` pass (~11 s cold, ~3 s
  cached).
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `lower_effects`,
  `typecheck`, `optimize`, `bce`, `codegen`, `runtime`, `toolchain`, `jit`,
  `runner`, `exec`), every file `<= 750 LOC`. CLI: `version`, `check
  [--parse|--admit|--nomain]`, `build`, `run`, `test [--parse|--typecheck|--admit|
  --native]`. Where it falls short of the design:
  * Proof obligations are admitted, never checked.
  * `Check::stack` is only the guard fault: a `stack` handler operation never
    runs, and a contained worker does not contain native stack exhaustion.
  * A `Check` handler covers only `divide` and `index` failures written
    directly in its `with` body, not in callees.
  * Suspending handlers (effects §3.2 case 3) and platform effects (§3.5,
    §3.6) are not implemented.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 2,598 `.honk` files across `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `proofs/`, `errors/`, and `errors_tc/`.
* **`stdlib/`**: 20 `.honk` files, each `<= 750 LOC`.
* **`honkc/`**: index file only; no `.honk` sources.
