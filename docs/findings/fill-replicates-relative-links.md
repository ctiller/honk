# What a fill literal does with a self-relative link is unstated

`docs/design/language/04.2-construction-contexts.md` says of `[v; n]`
that "`v` is evaluated once (even if `n == 0`) and replicated", and
`docs/design/language/03.9-relative-references.md` makes copying a value
holding a self-relative reference an error, listing `resize` fills and
non-literal `append` but not fill literals; it lets literal `..` and
`default<T>()` initialize links to `self` "without copying".

`tests/codegen/fill_evaluation.honk` expects `[Node { tick(), self }; 3]`
to give each slot a link to itself, and `grow.append([Node { tick(),
grow[0] }; 3])` each appended slot a link to `grow[0]`;
`tests/typing/appended_literals.honk` (line 94) expects the same of
`ns.append([Node { v: 4, next: ns[2] }; 2])`. So a replica re-encodes
each link at its own slot, which no text says. `honki` leaves both
undefined (`does not define this yet` at the fill).

Options: state that a fill re-encodes each replica's relative links at
its slot (the cases stand), or make a fill of such a value an error, as
a `resize` fill is (the cases change).
