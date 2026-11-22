# Shrink rejection oracles still pin non-contract wording after `is still used:`

`docs/design/07.2-diagnostics.md` specifies that the wording after
`is still used:` and `shrinks` vs `may shrink` in shrink diagnostics are not
contract, and acceptance oracles match up to `is still used`.

Trim the `message` frontmatter of these `tests/errors_tc/` cases accordingly:
* `shrink_holder_slot_field.honk`
* `shrink_holder_slot_store_through.honk`
* `shrink_holder_contents_own_store.honk`
* `shrink_param_contents_own_store.honk`
* `slice_ref_store_elem_view.honk`
* `store_source_merged_copy.honk`
* `shrink_readback_param_nested.honk`

Note: `shrink_readback_param_recursive.honk` is also accepted by `honki` (a
separate `honki` gap: the recursive call's `excl` lend of `pp` beside live `s`).
