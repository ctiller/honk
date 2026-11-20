# The reference checker does not locate an assigned enum literal

`honki/check/rebind.honk` roots a struct literal assigned to a place at
that place's root (`lit_into`), so its relative links are judged under
`docs/design/language/03.9-relative-references.md`. An assigned enum
variant literal lacks that destination.

`tests/storage/resizable_enum_relative_assignment_ok.honk` assigns
`h.r = R.A { v: 1, p: h.x }` within the same enclosing storage root.
It should print `5`, but the reference checker abstains at the link:
"a relative reference whose location's root honki does not judge yet".
The enum declaration is permitted; its self-relative payload is not bound.
Root the assigned variant literal at the assigned place, as for a struct
literal, while retaining the same-root check for relative stores.
