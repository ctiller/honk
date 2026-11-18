# `excl::S&` is both a right on `::S` and namespace `excl`'s `S`

`docs/design/language/14-grammar.md` §14 gives `type := lifetime? right?
"tracked"? (prim | qname tyargs? | ...)` with `qname := "::"? ident ("::"
ident)*`, and `excl`, `append` and `tracked` are identifiers elsewhere, so
`excl::S&` (no space) derives both as `excl` applied to `::S&` and as the
type `S` of a namespace `excl`. `tests/coverage/syn_qualified_and_bare_type_forms.honk`
uses only the spaced `excl ::S&`.

Evidence: `honki/syntax/parse_types.honk` takes the right whatever the
spacing, and `honki/check/names.honk`'s `look` resolves neither reading,
so `fn work(s: excl ::S&, n: i64)` with a global `struct S` ends "honki
does not define this yet: unknown type: S", spaced or not.

Options: (a) a right word before `::` is always a right (a namespace named
`excl` cannot qualify a type after a right-less position); (b) it is a
namespace qualifier, and a right before a global name needs a space or
parentheses; (c) whitespace decides, stated in §2 and §14.
