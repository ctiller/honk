# Returning a result of another array shape is unspecified

`tests/errors_tc/relative_result_multi_layout.honk` expects `fn
forward(first: Node&) -> i64, Node[..4] { return make(first); }`, where
`make` returns `i64, Node[2]` and `Node` holds a self-relative link, to be
rejected at the call with "a result containing relative links to its
destination cannot change representation".

No text says whether a `T[2]` result converts to a `T[..4]` one in a
returned call's results at all
(`docs/design/language/07.3-returns-and-placement.md`,
`docs/design/language/05.3-limited-arrays.md`), nor that a value holding
self-relative links may not (`docs/design/language/03.9-relative-references.md`
forbids copying it, but says nothing of a conversion built in place).

Evidence: `honki check` rejects at the case's 15:53 with "expected a value
of type (i64, Node[..4]), got (i64, Node[2])".

Options: (a) results never change array shape (the case's message
changes to a type mismatch); (b) a fixed array result converts to a
limited one, except where it holds self-relative links (the case
stands; §3.9 or §7.3 says so).
