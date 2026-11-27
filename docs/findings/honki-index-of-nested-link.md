# `honki` and `tests/` lag `.index_of` / `range_index` `Check::range` rules

Language §3.3 (`docs/design/language/03.3-the-array-family.md`), §9.3
(`docs/design/language/09.3-runtime-checks.md`), §10.5
(`docs/design/language/10-compilation-model.md`), and effects §3.3
(`docs/design/03.3-check-effect.md`) specify that `a.index_of(r [, msg])` and
`a.range_index(s [, msg])` require `sizeof(T) > 0`, check alignment and active
containment via `Check::range` (`(-1, 0, a.len)` on failed `index_of`;
`(lo, lo + s.len, a.len)` with active aligned `0 <= lo < a.len` else `-1` on
failed `range_index`), and discharge at tier `proven` under §10.5 (direct
unshrunk borrow, non-null `in P.a` link, or unshrunk single-array owned root).

`honki/check/indexing.honk`, `honki/run/indexing.honk`, and `honki/run/array.honk`
still reject inexact `.index_of` roots statically (including
`p.items.index_of(p.items[0].kid)`), omit `sizeof(T) > 0` and `msg` on
`.index_of`, get `stuck` on failed `index_of`, pass shrunk-tail `lo >= a.len`
on failed `range_index`, and copy `bytes_of` (`array.honk:225`) instead of
viewing `a`'s storage (language §12, breaking `index_of`/`range_index` on
`bytes_of` views); 19 cases (`tests/coverage/tcf_free_ref_foreign.honk`
and `tests/errors_tc/` cases `index_of_root.honk`, `index_of_sibling_field.honk`,
`index_of_sibling_element.honk`, `index_of_link_other_root.honk`,
`index_of_let_optional_other_root.honk`, `index_of_contents_rebound.honk`,
`index_of_field_beside_array.honk`, `index_of_param_sibling_field.honk`,
`index_of_holder_param_merged.honk`,
`index_of_holder_same_array_branches_reject.honk`,
`index_of_back_edge_regrouped.honk`, `index_of_back_edge_sibling_field.honk`,
`return_merge_index_of.honk`,
`relmisc_index_of_cond_param_reject.honk`, `root_struct_index_other_field.honk`,
`root_owner_foreign_index.honk`, `readback_writable_candidates.honk`,
`relative_link_elem_addr_wrong_pool_reject.honk`) still expect typecheck
rejection on `.index_of`.
