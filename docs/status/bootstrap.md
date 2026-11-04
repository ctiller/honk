# Bootstrap status

Dependencies: `rustc 1.98.1`, `cargo 1.98.1`, `git 2.53.0`.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass (4 repository gate tests in `crates/honk0/tests/repo_gates.rs` and 2 parse-suite integration tests in `crates/honk0/tests/parse_suite.rs`).
* **`crates/honk0`**: Front end implemented (`frontmatter`, `lexer`, `parser`, `resolve`, `loader`, `runner`); CLI supports `honk0 version`, `honk0 check --parse <file>`, and `honk0 test --parse` (verifying all 2,633 `.honk` files across `tests/` and `stdlib/`, including exact line/column/message matches on all 75 `phase: "parse"` rejection tests).
* **`crates/lean-kernel`**: `Level` enum defined.
* **`tests/`**: 2,613 `.honk` files across `syntax/`, `typing/`, `lifetimes/`, `codegen/`, `optimizer/`, `runtime/`, `storage/`, `stdlib/`, `threads/`, `packages/`, `effects/`, `proofs/`, `errors/`, and `errors_tc/` (665 `expect: "ok"`, 1,927 `expect: "reject"`, 21 `expect: "helper"`), all verified for frontmatter schema, `spec:` anchors, negative oracle controls, line/column bounds, and `counterpart` links by `enforce_acceptance_test_frontmatter_links`.
* **`stdlib/`**: 20 `.honk` standard library files (`std.honk`, `std/sort.honk`, `std/strings.honk`, `std/float_text.honk`, `json.honk`, `json/tree.honk`, `regex.honk`, `regex/engine.honk`, `dictionary.honk`, `binary.honk`, `base64.honk`, `math.honk`, `os.honk`, `vec.honk`, `csv.honk`, `slice_pool.honk`, `slice_pool_internal.honk`, `slot_pool.honk`, `exception.honk`, `ffi.honk`), each `<= 750 LOC`.
* **`honkc/`**: index file only; 0 `.honk` source files present.
