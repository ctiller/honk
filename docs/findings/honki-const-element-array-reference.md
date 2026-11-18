# An array of const values loses element const behind a reference or call

`docs/design/language/09.5-writability.md` forbids modifying a const
value's fields, and aliases are transparent (§3.2). `honki/check/places.honk`
(`elems_const`) knows only locals, fields and by-value parameters declared
an array of const values, so with `type Frozen = const Cell` honki accepts
`fn f(x: Frozen[2]&) { x[0].n = 9; }` and
`fn mk() -> Frozen[2] { ... }` followed by `var x = mk(); x[0].n = 9;`.

Fix: carry element const qualification in the array type (or on reference
targets and inferred locals) rather than on the declared place.
