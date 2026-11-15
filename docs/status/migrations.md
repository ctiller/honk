# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `f3cec97a` on
  `main` `8bf3d5a9`.
* **Specification**: done. The move and module rules are written into
  `docs/design/` on the branch.
* **Corpus and standard library**: rewritten. No `import`, `namespace`,
  `.=` or free `copy(x)` remains under `tests/` or `stdlib/`; the standard
  library is package `std`.
* **honki**: parser, module loader and module-aware names migrated; move,
  borrow, privacy and reference-level rules not yet checked. On the branch
  its `test` passes 2,727 cases, with 1,014 known, 261 unlisted and 17
  listed-but-passing failures.
* **honk0, honkc**: not migrated.
* **Gates on the branch**: `cargo test -p honk0 --test repo_gates` passes
  5 of 5. Acceptance suites and the C fixed point fail until the
  implementations are migrated.
