# honki does not locate an enum literal assigned to a place

`honki/check/rebind.honk` (`=`) roots a struct literal assigned to a
place at that place's root (`lit_into`, as a pushed literal is), so its
relative links are judged (§3.9,
`docs/design/language/03.9-relative-references.md`). An enum variant
literal assigned is not: `h.r = R.A { v: 1, p: h.x }` in
`tests/errors_tc/enum_self_relative_resizable.honk` (line 21, column 26)
is `honki does not define this yet: a relative reference whose
location's root honki does not judge yet`.

Rooting it there too would make honki accept that case, which expects a
rejection at the declaration of the resizable enum `R` whose variant `A`
holds a self-relative link; no sentence states that rejection
(`docs/findings/resizable-enum-self-relative-payload.md`). Fix: once that
question is settled, implement its answer, then root an assigned enum
literal as a struct literal is.
