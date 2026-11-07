# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~15 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,902 suite roots (`tests/` + `stdlib/`) in ~6 s: 2,037
  rejection tests matched, 835 programs run through the embedded `libtcc` JIT,
  every `spec` entry resolved; no known failures (`tests/baseline/honk0.txt`
  lists none), 100.0% passing.
* **`honk0 test --native`**: the same result in ~14 s: each of the 835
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
* **`tests/`**: 2,886 `.honk` files across `coverage/`, `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `programs/`, `globals/`, `proofs/`, `errors/`, and
  `errors_tc/`.
* **`stdlib/`**: 21 `.honk` files, including the prelude, each `<= 750 LOC`.
* **`honkc/`**: Honk sources, admit mode only, built by `honk0 build
  honkc/main.honk -o build/honkc0` (12–17 s); `honk0 check honkc/main.honk`
  passes. CLI: `version`, `lex`, `parse`, `dump`, `generate-fuzzers`. Demands
  in `honkc/demand/` cover tokens, the lexer, the AST, the parser and dump, and
  `generate-fuzzers`. Over the 2,696 files of `tests/` and `stdlib/`, checked
  against each file's frontmatter: `build/honkc0 lex` (1.3–2.0 s) reports
  errors in exactly the 6 parse rejections whose diagnostic is a lexer's, each
  at their line, column and message; `build/honkc0 parse` parses the 2,621
  other cases and matches 54 of the 75 parse rejections (the other 21 need
  checks honk0 makes after parsing). `build/honkc0 dump` output re-parses and
  dumps identically for all 2,675 files of `tests/`, `stdlib/` and `honkc/`
  that parse. `build/honkc0 generate-fuzzers honkc/main.honk` writes 12
  fuzzers over 33 files, one by `fuzz(gen)` with its 2 generator demands
  unproved; built (16–30 s) and run with `all 20000`, all 12 pass (4–11 s).
