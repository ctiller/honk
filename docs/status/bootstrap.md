# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~15 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 3,244 suite roots (`tests/` + `stdlib/`) in ~6 s: 2,236
  rejection tests matched (the 9 of `phase: "proof"` skipped, since honk0
  always runs as `--admit`), 955 programs run through the embedded `libtcc`
  JIT, 10 tool cases run (`tests/tools/`), every `spec` entry resolved; 3
  known failures listed in `tests/baseline/honk0.txt`, and no unlisted failure.
* **`honk0 test --native`**: the same counts, with no unlisted failure, in ~14 s: each of the 955
  programs is emitted as C99 and compiled with the host `cc` instead of the JIT.
  The strict-C gate (`cargo test`) builds copies of four cases, kept in
  `crates/honk0/tests/fixtures/`, with `-std=c99 -pedantic -Wall -Wextra
  -Werror`.
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `instances`,
  `lower_effects`, `typecheck`, `optimize`, `bce`, `codegen`, `runtime`,
  `toolchain`, `jit`, `runner`, `exec`, `cli`, `cli_build`, `tool_cases`),
  every file `<= 750 LOC`. CLI: tools §7.6's subset, `check <files>`,
  `build [-o|--lib|--header]`, `run [-- args]`,
  `test [--root|--parse|--typecheck|--native]` and `help`, with `--version`,
  `--admit`, `--stdlib` and `--color` (never colored), plus `check --parse`
  and `build --release` as its own extras: `build` uses the embedded tcc on
  Linux, and the host `cc -O1` under `--release`, for `--lib`, or when
  `HONK_CC` names a compiler. It reports a rejected input's first error,
  caches under the user's cache directory (`~/.cache/honk0`), and leaves
  nothing in the working directory but the outputs it names. It implements the current
  specification as the suite exercises it (capabilities and instances,
  `program`, borrow rights, interpolated literals, constant and atomic
  globals); `stdlib/` is written to it. No running case calls the real
  `Process::run` (only a fake handler), and its Windows path has not been
  compiled. It admits proof obligations without checking them.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 3,228 `.honk` files across `coverage/`, `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `programs/`, `globals/`, `proofs/`, `errors/`,
  `errors_tc/`, and `tools/`.
* **`stdlib/`**: 21 `.honk` files, including the prelude, each `<= 750 LOC`.
* **`honkc/`**: Honk sources, admit mode only, built by `honk0 build
  honkc/main.honk -o build/honkc0` (4.5 to 9 min on a loaded host); `honk0 check
  honkc/main.honk` passes. It holds a port of honk0's passes over a core IR
  (the loader and resolver, proof erasure, capability lowering, the type
  checker, the optimizer, bce and codegen), which `check`, `build`, `run` and
  `test` run. Of tools §7's interface it implements `check`, `build`, `run`,
  `test`, `help`, `--version`, `--message-format json`, `--color` (`auto`
  never colors), the
  diagnostic forms and exit statuses, and `generate-fuzzers`, which writes one
  file (`fuzz_main.honk` by default); `--stdlib` is accepted and unused,
  `check`, `build`, `run`, `test` and `obligations` without `--admit` are
  usage errors, and with it `obligations`, like `lsp`, exits 101, not yet
  implemented. `test` does not verify `// bce:` annotations. `build/honkc0 test --admit` (~1.5
  min) reports 4 failures, checks of
  `tests/coverage/eff_relative_ref_borrowed_pool.honk` and of the three
  cases `tests/baseline/honk0.txt` lists (`cycle_pool_swap`,
  `embed_file_nonliteral`, `for_range_index_type`), and with no
  `tests/baseline/honkc.txt` it stops there, before running programs. `lex`,
  `parse`, `dump` and `selftest` are its debugging aids. Demands in
  `honkc/demand/` cover tokens, the lexer, the AST, the parser and dump, and
  `generate-fuzzers`. `build/honkc0 selftest` (~1 min) measures the front end
  and `check` over the cases, reading frontmatter values as Honk literals and
  a rejection's `message` as contained in its diagnostic (testing.md): of the
  3,249 files of `tests/` and `stdlib/`, the lexer reports errors in 21, each
  a parse rejection matched at its line, column and message; the parser parses
  all 3,118 other cases and matches 103 of the 131 parse rejections (the other
  28 need checks honk0 makes after parsing); and all 3,484 files of `tests/`,
  `stdlib/` and `honkc/` that parse dump to text that re-parses and dumps
  identically; and `check --admit` (the whole pipeline) passes 943 of the 945
  valid cases of `tests/` (`expect: "ok"`, tool cases and package fixtures
  left out) and gives the case's line, column and message for 2,104 of the
  2,108 typecheck-phase rejections. `build/honkc0 generate-fuzzers
  honkc/main.honk` writes 12 fuzzers over 307 files, one by `fuzz(gen)` with
  its 2 generator demands unproved; built and run with `all 20000`, all 12
  pass.
