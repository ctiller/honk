# `tracked ::S` in a type is both a marker on `::S` and namespace `tracked`'s `S`

`docs/design/language/14-grammar.md` §14 gives `type := lifetime? right?
"tracked"? (prim | qname tyargs? | ...)` with `qname := "::"? ident ("::" ident)*`,
and `docs/design/language/14.1-statements-and-expressions.md`
§14.1 keeps `tracked` an identifier outside its syntactic forms, with no
rule like `append`'s ("a keyword only where a right begins a type"). So
with a namespace `tracked` declaring `S`, the type `tracked::S` derives
both as `tracked` on the global `::S` and as that namespace's `S`.

Evidence: `honki/syntax/parse_types.honk` always takes the marker, and
`honki/check/names.honk`'s `look` reports "does not define this yet" for
such a type when a namespace `tracked` is declared; in expressions,
`tracked::seven()` names the namespace
(`tests/syntax/contextual_word_namespace_ok.honk`).

Options: (a) in type position `tracked` before `::` is always the marker;
(b) it is a namespace qualifier when a namespace `tracked` is declared;
(c) whitespace decides, stated in §2 and §14.
