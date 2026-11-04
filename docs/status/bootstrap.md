# Bootstrap status

Dependencies: `rustc 1.98.1`, `cargo 1.98.1`, `git 2.53.0`.

* **Workspace gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass (4 repository gate tests in `crates/honk0/tests/repo_gates.rs`).
* **`crates/honk0`**: CLI entry point supporting `version` (`honk0 0.1.0`) and `help`; other subcommands exit 1.
* **`crates/lean-kernel`**: `Level` enum defined.
* **`honkc/`, `stdlib/`, `tests/`**: index files only; 0 `.honk` source or acceptance test files present.
