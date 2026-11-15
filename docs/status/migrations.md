# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `ebf2485b` on
  `main` `bb00f1d1`.
* **Specification**: done. The move and module rules are written into
  `docs/design/` on the branch.
* **Corpus and standard library**: rewritten mechanically. No `import`,
  `namespace`, `.=` or free `copy(x)` remains under `tests/` or `stdlib/`;
  the standard library is package `std`. Not yet checked by any
  implementation of the new rules.
* **honki**: not migrated. On the branch its `test` passes 281 cases, with
  1,104 known and 2,863 unlisted failures: it does not parse `use`,
  `copyable`, prefix `*`, `package` or `mod`.
* **honk0, honkc**: not migrated. `honk0 test --typecheck` on the branch
  reports 4,182 failures.
* **Gates on the branch**: `cargo test -p honk0 --test repo_gates` passes
  5 of 5; `cargo clippy -p honk0 --all-targets -- -D warnings` is clean.
  Acceptance suites and the C fixed point fail until the implementations
  are migrated.
