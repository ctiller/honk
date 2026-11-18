# honki checks `return … from` a generic with a reference result by value

`docs/design/language/07.9-return-from.md` (§7.9): "`E` is checked against
`R` as a returned value is". `tests/lifetimes/funval_return_roots.honk`
(line 97) writes `search(a) { v => return v[3] from search; }` where
`fn search<{F}>(xs: i64[:]) -> i64&`; a plain `return xs[0];` in
`search` binds the element by reference.

`honki check` reports "expected a value of type i64&, got i64" at 65:38,
the block's call `F(xs)` in `search`: the return to a generic target is
checked by its value type (`honki/check/extent.honk`, `generic_from_ok`),
so the element does not bind the reference result.

Fix: check `E` against a reference `R` as a plain return does (a place of
the pointee type binds by reference); the roots it carries are then
judged as for any reference result.
