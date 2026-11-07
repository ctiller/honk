# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~15 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,875 suite roots (`tests/` + `stdlib/`) in ~6 s: 2,037
  rejection tests matched, 808 programs run through the embedded `libtcc` JIT,
  every `spec` entry resolved; no known failures (`tests/baseline/honk0.txt`
  lists none), 100.0% passing.
* **`honk0 test --native`**: the same result in ~14 s: each of the 808
  programs is emitted as C99 and compiled with the host `cc` instead of the JIT.
  The strict-C gate (`cargo test`) builds copies of four cases, kept in
  `crates/honk0/tests/fixtures/`, with `-std=c99 -pedantic -Wall -Wextra
  -Werror`.
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `instances`,
  `lower_effects`, `typecheck`, `optimize`, `bce`, `codegen`, `runtime`,
  `toolchain`, `jit`, `runner`, `exec`), every file `<= 750 LOC`. CLI:
  `version`, `check [--parse|--admit|--nomain]`, `build`, `run`,
  `test [--parse|--typecheck|--admit|--native]`. It implements the current
  specification as the suite exercises it (capabilities and instances,
  `program`, borrow rights, interpolated literals, constant and atomic
  globals); `stdlib/` is written to it. No running case calls the real
  `Process::run` (only a fake handler), and its Windows path has not been
  compiled. It admits proof obligations without checking them.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 2,859 `.honk` files across `coverage/`, `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `programs/`, `globals/`, `proofs/`, `errors/`, and
  `errors_tc/`.
* **`stdlib/`**: 21 `.honk` files, including the prelude, each `<= 750 LOC`.
* **`honkc/`**: index file only; no `.honk` sources.
