# honki names a root struct component by its field alone

Language §3.4 (`docs/design/language/03.4-placement-rules.md`): each root
struct component is a storage of its own; §9.6: an `excl` parameter is
disjoint from every other. `honki/check/roots.honk` (`owner`) roots a
component at its field's name token at the owner's depth, so two owners'
components of one field at one depth are one root. With `root struct S {
first: i64[>..<], second: i64[>..<] }`:

* `tests/errors_tc/root_owner_alias_shrink.honk`: inside `fn use(a: S&,
  b: excl S&)`, honki rejects `b.first.clear()` at 14:5 while `r .=
  a.first[0]` lives ("r ... may refer into b.first"), though `b` is
  excl; the case's error is at main's `use(s, excl s)` (17:90).
* `var s = ...; var t = ...; let r .= t.first[0]; s.first.clear();
  print(f"{r}");` is rejected ("it may refer into s.first"); it needs an
  ok case.
* `honki/check/rootstruct.honk` (`comp_call_shrinks`) takes a call lending
  an owner excl as a shrink of a component only where no variable or
  capture in reach but the owner, or one viewing it alone, has a type
  that may lead to a root struct with that field (`lone_owner`, any
  instance), else of the owner's root alone, as before: with `var t`
  beside `s`, `let r .= s.first[0]; use(excl s); print(f"{r}
  {t.first[0]}");` (`use` clearing `s.first`) is accepted, and so is the
  same inside `fn relay(a: S&, s: excl S&)`; each needs a reject case.

See also `honki-relative-store-root-identity.md`.

Fix: name a component by its owner and field (as
`honki/check/relresult.honk` `node_term` does), and drop `lone_owner`.
