# A multi-name `.=` of a call with a value result

`tests/codegen/multi_value_reference_results.honk` (line 113) writes
`let rs, rn .= one(sx, sy);` where `one` returns `u8[:]&, i64`, and expects
`rn` to be `5`. `docs/design/language/03.8-references.md` (§3.8) says only
that "`let r .= e;` and `var r .= e;` bind `r` as a reference"; nothing says
what a name bound by `.=` to a non-reference result is. For one name,
`honki` rejects `let r .= five();` (".= binds a reference: the initializer
must be a reference, a slice, or storage").

`honki/check/tuples.honk` binds `let a, b .= f()` when every result is a
plain reference and reports "does not define this yet" otherwise.

Options: such a name binds the value (a copy, as `=` would); or a
temporary the reference names; or every result of a multi-name `.=` must
be a reference (the case then rejects or changes line 113).
