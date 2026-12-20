# Variant branch checks

Branches of different variants of one enum, `break` values included,
widen to the enum: fixed mode when all variants are fixed-size, else
variable mode (language §6.4 rule 4, §8.2). Branches of two enums stay an
error. `array_variant_join`: an array literal with no type given whose
elements are of one enum's variants and the enum itself joins to the enum
as branches do (§4.2, §6.4 rule 4). `array_variant_join_generic`: one
whose first element's type is known checks the later elements against
it, so a generic enum's variants keep its type arguments.
`array_variant_join_calls`: a call's element after a variant's joins too.

honkc chooses the mode from the branches alone: a later use that needs
variable mode (an `Enum..&` parameter, an `&` payload binder) does not
widen the join. §6.4 rule 4 and §8.2 say such a use does; that widening
is not implemented yet.

honkc also joins a variant with its enum, and an enum in fixed mode with
one in variable mode. The text does not say which mode the latter takes;
honkc currently gives it variable mode, pending
[the finding](../../../../docs/findings/variant-join-mode.md).

`join_*`: a join of variants holds the references its branches hold, not
those another variant of the enum could. `bare_pad_*`: a variable-mode
payload is laid out without the padding a bare `pad` inserts in a variant's
own value, and every read and copy between the two uses each one's offsets.

`reference_copies*`: a reference to a variant, or a `copy` of one, where the
enum's value goes is the value it names (§4.1), in every place a value goes.
`reference_calls`: the same for a call, a block or an `if` whose value is
such a reference.
`reference_block_literals`: the same for a block literal's call.
`reference_block_literal_array`: one whose value is a reference to an
array, where a variable array goes, is not such a call.
`reference_block_literal_*`: a block literal's value that is a variant
literal or a reference after statements, and one that is a reference to a
variable-mode value, which the block gives by reference (§7.6).
`block_literal_slices`: one whose value is a fixed or limited array, where
a slice goes.
`reference_written`: `&w` written out, of a fixed-mode enum or of a
reference to one, where the enum's variable mode goes.

`reference_call_fields`: a call returning a reference to a variant, given
where a fixed-mode enum field, payload or element goes.

`mode_copy_*`: a variable-mode value, or a reference to one, where its enum's
fixed mode goes is copied only by `copy` (§4.1): a call's result is taken
as it is, but not as the value of a branch, a block or a body, as honki has
it, unless the branch is of a body's value or a return value.
`mode_copy_calls` and `mode_copy_tail_branches` give what is taken.
`mode_copy_limited_array`: another fixed-size destination takes a non-fixed
value as before.

`format_hook_varint`: a format taking an i64 by reference still renders a
varint field's value, beside the formats that tell an enum's modes apart.

The runner checks honkc on each backend at -O0, -O1 and -O2. With
`--honki <honki>` it also checks that honki prints each accepted case's
expected output, except for cases marked `honki_differs`, which name the
finding that says why.

- [Runner](run.py)
- [Cases](cases.json)
