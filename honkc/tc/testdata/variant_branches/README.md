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

An unannotated local of an enum's fixed mode, or of one of its variants,
is variable-mode where a use needs that (§4.4, §8.2): an `&` payload
binder on it, or a call none of whose candidates applies otherwise (the
local passed, `&` of it, or a local bound to `&` of it). honkc gives such a
use a reference `Shape..&` to the local's storage, the two modes having one
layout except for bare `pad` fields; it makes none to those, nor to a
resizable enum, whose reference is a header. The local then is a `Shape..`
(§4.4), which honkc does not retype: it refuses every other use of it,
anywhere in its scope, that a `Shape..` does not allow or gives another
meaning (`view_*_reject`), and accepts a match on it, its text, `==`, a
dispatch on its variant, `copy` of it and returning it. Which uses widen a
local is [a question](../../../../docs/findings/which-uses-widen-a-local.md). An
annotated local keeps the mode written, pending
[the finding](../../../../docs/findings/annotated-fixed-mode-to-variable-mode-ref.md).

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

`lend_*`: an unannotated local of a variant's type lent where a reference to
its enum goes is of the enum's type (§4.4, §8.2): its text, read before the
call in a loop, is of what the call wrote; a use as the variant before the
call is an error. `lend_variant_field_moves` is
honki/tests/typing/variant_field_moves.honk.

`program_*`: a program's parameters of every size class, which `build`
copies into the handle and `run` passes on (§11.3), and the parameters
refused as not flat at any depth (§1.1). program_two_resizable: several
resizable parameters, kept in turn in the handle's last field, so the
handle is resizable: program_packed_nested holds one in another handle and
in a struct, abandons it and aborts with it unrun, and
program_resizable_field_reject puts one before a struct's last field.
program_with_region: a handle run in an unwinding `with`'s region moves
there, as from a local (§9.8).

The runner checks honkc on each backend at -O0, -O1 and -O2. With
`--honki <honki>` it also checks that honki prints each accepted case's
expected output, except for cases marked `honki_differs`, which name the
finding that says why.

- [Runner](run.py)
- [Cases](cases.json)
