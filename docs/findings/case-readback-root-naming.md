# Two read-back/slot-read return tests expect the parameter/slot name instead of recorded storage

Language §9.5 (`docs/design/language/09.5-writability.md`, rule 3) specifies
that whenever single-root precision knows the underlying recorded storage
(including for a slice or reference slot read through a reference parameter in
a recursive function), return diagnostics name that recorded storage rather
than the bounding parameter or slot.

Two `tests/errors_tc/` cases currently expect the bounding parameter/slot name
instead of the recorded storage that `honki` reports:
* `tests/errors_tc/param_links_readback.honk`: expects `ls`, should expect `ws`;
* `tests/errors_tc/slice_view_recursive.honk`: expects `t`, should expect `buf`.

Update both cases' `message` frontmatter to expect `ws` and `buf` (and update
compiler baselines if needed).
