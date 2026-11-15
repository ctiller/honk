# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `0673e7dc` on
  `main` `9619c137`; `main` has moved since and is not yet merged.
* **Specification**: done. The move and module rules are written into
  `docs/design/` on the branch.
* **Corpus and standard library**: migrated, the `zlib` port included.
* **Sources**: `honkc`'s and `honki`'s own sources are in the new language.
* **honki**: migrated. On the branch its `test` passes 3,177 cases, with
  874 known failures and no unlisted failures.
* **honk0, honkc**: migrated. On the branch `honk0 test` reports 223 known
  failures and stage-2 `honkc test` 221, each with no unlisted failures;
  the baselines name what they do not check yet: written borrows at
  reference destinations, moves, privacy, and `show` hooks.
* **Gates on the branch**: the stage-2 and stage-3 C are identical;
  `cargo fmt --check`, clippy and `cargo test -p honk0 --test repo_gates`
  pass; the full `cargo test` and the native suite are not yet run.
