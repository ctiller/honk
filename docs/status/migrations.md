# Migrations

Each migration below is a local branch that changes the specification,
the implementations, the standard library and the acceptance corpus
together. `main` follows the specification as it stands until one lands.

## moves-and-modules

Move by default, written borrows and references as values; modules
replacing namespaces and imports.

* **Branch**: `migration-moves-and-modules` (local), at `63866e45`, with
  `main` merged through `d6ac2ace`.
* **Specification**: not acceptable as written. The branch's move and
  module text carries recommendations the owner never answered (MO23–MO32
  and others), and departs from his answers MO9a and MO19b. The move and
  module rules are to be written afresh from his answers; the branch is
  not to land as it is.
* **Corpus and standard library**: migrated, the `zlib` port included;
  every `pub fn` that performs effects writes its row.
* **Sources**: `honkc`'s and `honki`'s own sources are in the new language.
* **honki**: migrated. On the branch its `test` passes 3,289 cases, with
  789 known failures and no unlisted failures; written borrows at slice,
  field, element and typed-`let` destinations, `T&&`, and some module rules
  are not yet checked.
* **honk0, honkc**: migrated. On the branch `honk0 test` reports 138 known
  failures and stage-2 `honkc test` 147, each with no unlisted failures; the
  baselines name what they do not check yet: written borrows, `T&&`, moves,
  privacy, and parts of the `show` hooks.
* **Gates on the branch**: `cargo fmt --check`, clippy, the full
  `cargo test --workspace`, and the stage-2 and stage-3 C fixed point pass.
