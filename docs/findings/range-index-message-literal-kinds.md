# Whether an interpolated or raw literal is a `range_index` message is unstated

`docs/design/language/03.3-the-array-family.md` makes `range_index`'s and
`check_length`'s `msg` "a string literal", while the same section calls
`f"..."` an interpolated literal beside a "plain string literal", and
`docs/design/language/02-lexical-structure.md` §2.2 lists string,
interpolated string and raw string separately.

Evidence: honki built from this change rejects
`a.check_length(2, f"x{1}")` (".check_length takes its abort message as a
string literal") but accepts a `"""` raw string; main's honki accepted
both. `tests/errors_tc/range_index_message_literal.honk` covers only a
variable, and links `docs/design/language/05.3-limited-arrays.md`, which
says nothing of `range_index`.

Options: (a) `"..."` and raw strings only; (b) any literal, `f"..."`
included. Either way the case should link §3.3.
