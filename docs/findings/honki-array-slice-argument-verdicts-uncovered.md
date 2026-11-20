# Array-to-slice store summaries retain unrelated parameter roots

`docs/design/language/03.10-slices.md` converts an array argument to a
whole-array slice. `tests/errors_tc/array_slice_fixed_store_outlives_reject.honk`
and its growing-array neighbor cover storing that view past its array's
scope under §9.2. The reference checker rejects both, but points at the
whole Fragment literal rather than its stored slice expression.

`tests/lifetimes/array_slice_argument_static_stores_ok.honk` chooses a
static string using an array parameter's length, and
`tests/lifetimes/array_slice_argument_static_fields_ok.honk` copies a
holder of a static string out of an array parameter. Both use the result
after the source array's block ends; their static views outlive it.
The reference checker rejects both as storing a reference rooted at its
array parameter, including with explicit slice arguments.

Narrow `honki/check/storesum.honk` summaries to roots actually held in
stored values: a scalar condition does not become a reference root, and
a holder read preserves the roots of its fields. Keep the two outlives
rejections when the stored view really does point into the source array.
