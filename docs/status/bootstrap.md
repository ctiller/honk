# Bootstrap status

Dependencies: `rustc 1.98.1`, `cargo 1.98.1`, `git 2.53.0`.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass (4 repository gate tests in `crates/honk0/tests/repo_gates.rs`).
* **`crates/honk0`**: CLI entry point supporting `version` (`honk0 0.1.0`) and `help`; other subcommands exit 1.
* **`crates/lean-kernel`**: `Level` enum defined.
* **`tests/`**: 2,613 `.honk` files across `syntax/`, `typing/`, `lifetimes/`, `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`, `packages/`, `effects/`, `proofs/`, `errors/`, and `errors_tc/` (665 `expect: "ok"`, 1,927 `expect: "reject"`, 21 `expect: "helper"`), all verified for frontmatter schema, `spec:` anchors, negative oracle controls, line/column bounds, and `counterpart` links by `enforce_acceptance_test_frontmatter_links`.
* **`stdlib/`**: 20 `.honk` standard library files (`std.honk`, `std/sort.honk`, `std/strings.honk`, `std/float_text.honk`, `json.honk`, `json/tree.honk`, `regex.honk`, `regex/engine.honk`, `dictionary.honk`, `binary.honk`, `base64.honk`, `math.honk`, `os.honk`, `vec.honk`, `csv.honk`, `slice_pool.honk`, `slice_pool_internal.honk`, `slot_pool.honk`, `exception.honk`, `ffi.honk`), each `<= 750 LOC`.
* **`honkc/`**: index file only; 0 `.honk` source files present.
