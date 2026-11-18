# honki types an array literal by its first element

`docs/design/language/04.2-construction-contexts.md` (§4.2): array
literals "infer the minimum shape required by their elements ... (§4.4,
§6.4)"; §6.4 rule 5 (`docs/design/language/06.4-control-expressions.md`):
fixed-size array branches of different lengths widen to an owned `T[]`.
`tests/typing/variable_size_literals.honk` (line 62) builds a literal of
`Txt` arrays of different lengths.

`honki check` reports "2 element(s) do not fill Txt[1]" at 62:40, and a
probe `let a = [[1], [2, 3]];` gives "2 element(s) do not fill i64[1]":
`honki/check/literals.honk` takes the first element's type as the
element type.

Fix: join the elements' types (as branches join) before checking each
element at the joined type.
