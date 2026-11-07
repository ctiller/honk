# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~15 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,905 suite roots (`tests/` + `stdlib/`) in ~6 s: 2,038
  rejection tests matched, 837 programs run through the embedded `libtcc` JIT,
  every `spec` entry resolved; no known failures (`tests/baseline/honk0.txt`
  lists none), 100.0% passing.
* **`honk0 test --native`**: the same result in ~14 s: each of the 837
  programs is emitted as C99 and compiled with the host `cc` instead of the JIT.
  The strict-C gate (`cargo test`) builds copies of four cases, kept in
  `crates/honk0/tests/fixtures/`, with `-std=c99 -pedantic -Wall -Wextra
  -Werror`.
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `instances`,
  `lower_effects`, `typecheck`, `optimize`, `bce`, `codegen`, `runtime`,
  `toolchain`, `jit`, `runner`, `exec`), every file `<= 750 LOC`. CLI:
  `version`, `check [--parse|--admit|--nomain]`, `build [--release]` (the embedded
  tcc on Linux; `--release` uses the host `cc -O1`), `run`,
  `test [--parse|--typecheck|--admit|--native]`. It implements the current
  specification as the suite exercises it (capabilities and instances,
  `program`, borrow rights, interpolated literals, constant and atomic
  globals); `stdlib/` is written to it. No running case calls the real
  `Process::run` (only a fake handler), and its Windows path has not been
  compiled. It admits proof obligations without checking them.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 2,889 `.honk` files across `coverage/`, `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `programs/`, `globals/`, `proofs/`, `errors/`, and
  `errors_tc/`.
* **`stdlib/`**: 21 `.honk` files, including the prelude, each `<= 750 LOC`.
* **`honkc/`**: Honk sources, admit mode only, built by `honk0 build
  honkc/main.honk -o build/honkc0` (~1.2 s); `honk0 check honkc/main.honk`
  passes (~0.8 s). Of tools §7's interface it implements `help`, `--version`,
  `--message-format json`, `--color` (`auto` never colors), the diagnostic
  forms and exit statuses, and `generate-fuzzers`, which writes one file
  (`fuzz_main.honk` by default); `--stdlib` is accepted and unused, `check`,
  `build`, `run`, `test` and `obligations` without `--admit` are usage errors,
  and with it, like `lsp`, exit 101, not yet implemented. `lex`, `parse`,
  `dump` and `selftest` are its debugging aids. Demands in `honkc/demand/`
  cover tokens, the lexer, the AST, the parser and dump, and
  `generate-fuzzers`. `build/honkc0 selftest` (~1 s) measures the front end
  over the cases, reading frontmatter values as Honk literals and a
  rejection's `message` as contained in its diagnostic (testing.md): of the
  2,910 files of `tests/` and `stdlib/`, the lexer reports errors in 12, each
  a parse rejection matched at its line, column and message; the parser parses
  all 2,808 other cases and matches 79 of the 102 parse rejections (the other
  23 need checks honk0 makes after parsing); and all 2,866 files of `tests/`,
  `stdlib/` and `honkc/` that parse dump to text that re-parses and dumps
  identically. `build/honkc0 generate-fuzzers honkc/main.honk` writes 12
  fuzzers over 35 files, one by `fuzz(gen)` with its 2 generator demands
  unproved; built (~9 s) and run with `all 20000`, all 12 pass (~4.5 s).
