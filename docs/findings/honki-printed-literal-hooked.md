# honki renders a printed interpolated literal through a `u8[:]&` hook

`docs/design/language/03.7-strings.md` (§3.7): an interpolated literal
"constructs a fresh string, a `u8[>..]`", and "An overload taking `T` by
reference receives the storage holding `T` (preserving writability, §9.5)".
`honki/check/expr.honk` (`printable`) treats `print(f"…")`'s literal, which
it types `u8[:]`, as a read-only temporary handed to a program's `u8[:]&`
hook, so any such hook that writes its parameter is rejected once an
interpolated literal is printed: `tests/codegen/rendered_reference_results.honk`
and `tests/lifetimes/format_reference_pointees.honk` (both ok).

Skipping the literal there (observed on a branch build) exposes two more
gaps. (1) The holes' own read-only origins go unjudged, so these reject
cases, rejected today only through the literal, are accepted:
`tests/errors_tc/format_slice_ref_binder.honk` (a by-value `for` binder),
`format_slice_ref_const_slices.honk` (elements of a `const` slice),
`format_slice_ref_match.honk` (a by-value `match` binder's field),
`format_shrinks_later_arg_format.honk` (reported at 24:14, not 24:5).
(2) The run then hands some hooks a copy: in `format_reference_pointees`,
parts of values rendered through reference parameters (`arrays(sa)`
leaves `11 21`, expects `12 22`); in `rendered_reference_results`,
`views.push(h[..])`'s result renders `0`, expects `4`.

It also stops `tests/errors_tc/format_slice_ref_elem_store.honk` and
`format_slice_ref_field_store.honk` at their hooks' writes (15:56, 16:56).
Without printed literals (`format(o, f"{ss}")`, `print(z)`) honki
accepts both: the hook re-pointing the element to `B::bytes()[1..]` is
no store of a view of `g`.

Fix: never render the literal through a hook; judge each hole's origin
(binders, `const` slice elements) and hand hooks the storage in the run.
