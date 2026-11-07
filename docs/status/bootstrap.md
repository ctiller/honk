# Bootstrap status

Dependencies, as last run (Linux x86_64): `rustc 1.97.1`, `cargo 1.97.1`,
`git 2.51.0`, `gcc 15.2.0` (the `cc` toolchain; `clang` on that host is a
wrapper around the same gcc). Windows builds the embedded `libtcc` with MSVC
`cl.exe` / `lib.exe`; no Windows result is recorded.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, and `cargo test --workspace` (~15 s warm, including
  the strict-C gate) pass.
* **`honk0 test`**: 2,691 suite roots (`tests/` + `stdlib/`) in ~2 s: 24
  rejection tests matched, no programs run, every `spec` entry resolved; 2,636
  known failures listed in `tests/baseline/honk0.txt`, 2.0% passing. `tests/`
  is written to the current specification (capabilities, `program`,
  interpolated literals, constant and atomic globals), which honk0 does not
  implement yet, so nearly every case is a known failure; `stdlib/` is
  honk0's and still uses the earlier effects forms (prelude `effect`
  declarations, `default handler`s).
* **`honk0 test --native`**: the same result; with no programs run, no
  emitted C99 is compiled. The strict-C gate (`cargo test`) builds copies of
  four cases, kept in `crates/honk0/tests/fixtures/` in the language honk0
  compiles today, with `-std=c99 -pedantic -Wall -Wextra -Werror`.
* **`crates/honk0`**: Rust bootstrap compiler (`frontmatter`, `lexer`,
  `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `lower_effects`,
  `typecheck`, `optimize`, `bce`, `codegen`, `runtime`, `toolchain`, `jit`,
  `runner`, `exec`), every file `<= 750 LOC`. CLI: `version`,
  `check [--parse|--admit|--nomain]`, `build`, `run`,
  `test [--parse|--typecheck|--admit|--native]`. It implements the earlier
  effects design, not the current capabilities: it infers effect rows and
  implements the platform effects, `Foreign`, `Thread`, and default handlers
  from `stdlib/prelude.honk`; no running case calls the real `Process::run`
  (only a fake handler), and its Windows path has not been compiled. It admits
  proof obligations without checking them.
  Its other gaps found so far are cases its baseline lists.
* **`crates/lean-kernel`**: `Level` enum only.
* **`tests/`**: 2,675 `.honk` files across `syntax/`, `typing/`, `lifetimes/`,
  `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`,
  `packages/`, `effects/`, `programs/`, `globals/`, `proofs/`, `errors/`, and
  `errors_tc/`.
* **`stdlib/`**: 21 `.honk` files, including the prelude, each `<= 750 LOC`.
* **`honkc/`**: index file only; no `.honk` sources.
