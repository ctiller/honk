# §5.2 says a reference loaded from storage never points into a grow-shrink array; a self-relative link does

`docs/design/language/05.2-grow-shrink-arrays.md` (Variable-only references):
"References or slices retrieved from fields, elements, or globals never point
into a grow-shrink array's elements and are disregarded by this check." A
self-relative link "points strictly within the same enclosing array"
(`docs/design/language/03.9-relative-references.md`), and read-back rule 5
(`docs/design/language/09.5-writability.md`) roots its load at its holder's
root. So `gsn[0].next`, where `gsn: N[>..<]` holds `N { next: self }`, points
into gsn's elements; `tests/errors_tc/growshrink_slot_relative.honk` relies on that.

honki (`honki/check/roots.honk` `owner`) roots such a load at gsn when it is
bound to a local, but lets it be stored: with `var hold: N&[>..]`,
`hold.push(gsn[0].next); gsn.clear(); print(f"{hold[0].v}");` is accepted, and
its run prints 7 after the clear. `hold.push(gsn[0])` is rejected ("storing a
reference into gsn, which holds a grow-shrink array").

Options: exempt self-relative loads from the §5.2 sentence (the push is then an
error at the store), or rule out self-relative links in grow-shrink elements.
