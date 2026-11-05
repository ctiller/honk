# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~11 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,624 suite roots (`tests/` + `stdlib/`) in ~5 s through
  the in-process `libtcc` JIT: 1,913 rejection tests matched, 677 programs run
  against their oracles, every `spec` entry resolved; 11 known failures listed
  in `tests/baseline/honk0.txt`, 99.6% passing.
* **`honk0 test --native`**: the same programs through emitted C99 compiled
  with `-std=c99 -pedantic -Wall -Wextra -Werror`, with the same result
  (~11 s cold, ~5 s cached).
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `lower_effects`,
  `typecheck`, `optimize`, `bce`, `codegen`, `runtime`, `toolchain`, `jit`,
  `runner`, `exec`), every file `<= 750 LOC`. CLI: `version`,
  `check [--parse|--admit|--nomain]`, `build`, `run`,
  `test [--parse|--typecheck|--admit|--native]`. It admits proof obligations without checking them, and has
  neither platform effects (operating-system access is `extern fn`), which
  have no cases yet, nor suspending handlers that keep `k` past the operation
  (effects §3.2 case 3). Other gaps
  found so far are cases its baseline lists, among them the overflow and
  narrowing-conversion checks, which it compiles only under a
  `// runtime-define: GS_DEBUG=1` line.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 2,609 `.honk` files across `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `proofs/`, `errors/`, and `errors_tc/`.
* **`stdlib/`**: 20 `.honk` files, each `<= 750 LOC`.
* **`honkc/`**: index file only; no `.honk` sources.
