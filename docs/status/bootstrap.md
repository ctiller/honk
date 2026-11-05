# Bootstrap status

Dependencies: `rustc 1.98.1`, `cargo 1.98.1`, `git 2.53.0`, MSVC `cl.exe` / `lib.exe` (for embedded `libtcc` build).

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `honk0 test` pass.
* **`crates/honk0`**: Complete Rust bootstrap compiler implemented across `frontmatter`, `lexer`, `parser`, `expansion_bind`, `resolve`, `erase_proofs`, `lower_effects`, `typecheck`, `optimize`, `bce`, `codegen`, `runtime`, `toolchain`, `jit`, `runner`, and `exec`, with every source file `<= 750 LOC`. CLI supports `honk0 version`, `honk0 check [--parse|--typecheck]`, `honk0 build`, `honk0 run`, and `honk0 test [--parse|--typecheck|--admit]`.
* **Test suite (`honk0 test`)**: Verifies all 2,624 suite roots (`tests/` + `stdlib/`) in ~3.0 s using parallel sharded in-process `libtcc` JIT workers with completion-edge notification and frontmatter timeout tiers (`"short"`, `"moderate"`, `"long"`, `"eternal"`): 1,925 rejection tests matched (`phase: "parse"` and `phase: "typecheck"`) and 670 programs compiled and executed against `stdout` / `stderr` / `exit` oracles.
* **`crates/lean-kernel`**: `Level` enum defined (proof obligations admitted in `honk0`).
* **`tests/`**: 2,609 `.honk` files across `syntax/`, `typing/`, `lifetimes/`, `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`, `packages/`, `effects/`, `proofs/`, `errors/`, and `errors_tc/`, all verified by `enforce_acceptance_test_frontmatter_links`.
* **`stdlib/`**: 20 `.honk` standard library files (`std.honk`, `std/sort.honk`, `std/strings.honk`, `std/float_text.honk`, `json.honk`, `json/tree.honk`, `regex.honk`, `regex/engine.honk`, `dictionary.honk`, `binary.honk`, `base64.honk`, `math.honk`, `os.honk`, `vec.honk`, `csv.honk`, `slice_pool.honk`, `slice_pool_internal.honk`, `slot_pool.honk`, `exception.honk`, `ffi.honk`), each `<= 750 LOC`.
* **`honkc/`**: index file only; 0 `.honk` source files present.
