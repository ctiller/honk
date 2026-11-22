# Existing tests pass bare non-reference lvalues to `.==` / `.!=`

Language §3.8 (`docs/design/language/03.8-references.md`) requires both
operands of `.==` and `.!=` to be explicit reference or optional expressions
(or `null` for optionals), rejecting bare non-reference lvalues.

Existing tests under `tests/` still pass bare lvalues (requiring `&` or
conversion to reject cases):
* `tests/typing/named_const_readonly_refs.honk` (`K .== other`, `c .== K`, `view .== K`)
* `tests/typing/u64_cmp_readonly_refs.honk` (`k .== other`, `c .== k`)
* `tests/syntax/syntax_additions.honk` (`n0 .== pool[0]`, `pool[1] .!= n1`)
* `tests/typing/varint_field_references.honk`, `tests/errors_tc/varint_field_ref_identity.honk`
* `tests/codegen/slice_move.honk`, `tests/codegen/relative_reference_of.honk`
* `tests/stdlib/stdlib_slice_pool_copy.honk`, `stdlib_slot_pool_builder.honk`, `stdlib_slot_pool_values.honk`
* `tests/effects/handler_member_narrowing_ends.honk`, `tests/lifetimes/format_storage_keeps.honk`, `tests/typing/const_for_control.honk`

Update `honki` (and `honk0`/`honkc`) to reject bare lvalues on `.==`/`.!=`,
update those tests to write explicit `&`, and add a reject case for scalar
`x .== y`.
