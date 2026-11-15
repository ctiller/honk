# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `a3c7554c` on
  `main` `6e834494`.
* **Specification**: done. The move and module rules are written into
  `docs/design/` on the branch.
* **Corpus and standard library**: not migrated. 810 `.=` sites and 3,920
  files with `import` remain under `tests/`; 42 and 12 under `stdlib/`.
* **honki**: not migrated.
* **honk0, honkc**: not migrated.
* **Gates on the branch**: `cargo test -p honk0 --test repo_gates` passes
  4 of 5; the spec-link gate fails on three cases citing a removed
  heading. Acceptance suites not run.
