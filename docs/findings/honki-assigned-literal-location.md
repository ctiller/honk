# honki does not locate a literal assigned to a place

`honki/check/rebind.honk` (`=`) gives a struct literal assigned to a place
no destination root (`lit_into`), so its relative links are not judged:
`blobs[0].s = S { t: blobs[0].ts[2], k: 6 }` and `h.r = R.A { v: 1, p:
h.x }` are `honki does not define this yet` in
`tests/codegen/render_self_relative_hooks.honk` (line 28),
`tests/errors_tc/format_self_relative_by_value.honk` (25) and
`tests/errors_tc/enum_self_relative_resizable.honk` (21).

Rooting the literal at the place (`owner(l)`) lets the first run, but
the two rejection cases then run to completion and are accepted: honki
does not implement the errors they expect, a by-value `format` overload
of a type holding self-relative links
(`docs/design/language/03.9-relative-references.md`) and the resizable
enum `R` whose other variant holds one (§3.5). Fix: implement those two
rejections, then root an assigned literal at its place, as a pushed one
is.
