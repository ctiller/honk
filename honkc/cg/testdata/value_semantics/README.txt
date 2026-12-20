C value semantics regressions. Run from any directory with an already built compiler:

python3 honkc/cg/testdata/value_semantics/run.py --honkc /absolute/path/to/honkc

relative_equality checks self-relative member addresses in distinct objects,
checked array indexes, slices, optional null links, nested aggregates, and the
large aggregate equality path. Expected values follow reference address identity.
nonnegative_lengths checks all four tautological length comparisons, exactly
one evaluation of each operand, an ordinary signed field named len, and an
explicit narrowing conversion that can make a nonnegative length negative.
fixed_from_variable copies a variable-mode ADT's payload by its tag into a
fixed-mode one at each level: the C must show GCC no path that leaves it unset.
fixed_from_variable_union does so for variants of different sizes and then
copies the result whole: the rest of the union must not read as unset.
bounded_length_method preserves the failing method/temporary argument shape:
a compact u8[..16] length widened to i64 is compared with zero, and the
method returns an optional reference into its receiver. The C compile must
succeed with the normal warnings-as-errors settings.
return_defer_copy checks both constant-selected alternatives of a tail if,
an explicit return versus a different tail local, an aggregate copy, and a
true named result whose defer must still affect the returned storage.
bare_pad_copies copies a variable-mode value where its fixed mode goes: the
payload without its bare padding is put at the fixed-mode variant's offsets.
No acceptance test, interpreter, or specification file is changed.
