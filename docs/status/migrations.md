# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `143891fc` on
  `main` `6228e90e`.
* **Specification**: done. The move and module rules are written into
  `docs/design/` on the branch.
* **Corpus and standard library**: rewritten. No `import`, `namespace`,
  `.=` or free `copy(x)` remains under `tests/` or `stdlib/`; the standard
  library is package `std`.
* **honki**: migrated. On the branch its `test` passes 2,983 cases, with
  1,025 known failures and no unlisted failures. The baseline names the
  rules it does not check yet: privacy and inline modules, written borrows
  at reference destinations, reference levels in comparisons, and moves
  through match binders and captures.
* **honk0, honkc**: not migrated.
* **Gates on the branch**: `cargo test -p honk0 --test repo_gates` passes
  5 of 5. honk0's and honkc's acceptance suites and the C fixed point fail
  until they are migrated.
