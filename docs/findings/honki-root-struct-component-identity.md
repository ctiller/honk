# honki names a root struct component by its field alone

Language §3.4 (`docs/design/language/03.4-placement-rules.md`): each root
struct component is a storage of its own; §9.6: an `excl` parameter is
disjoint from every other. `honki/check/roots.honk` (`owner`) roots a
component at its field's name token at the owner's depth, so two
parameters' components of one field are one root, and a component
reached through a reference field is no root of the local's:

* `tests/errors_tc/root_owner_alias_shrink.honk`: inside `fn use(a: S&,
  b: excl S&)`, honki rejects `b.first.clear()` at 14:5 while `r .=
  a.first[0]` lives ("r ... may refer into b.first"), though `b` is
  excl; the case's error is at main's `use(s, excl s)` (17:90);
* `tests/errors_tc/root_stored_owner_shrink.honk`: `let r .=
  h.s.first[0];` (`h.s: S&` naming `s`) then `use(excl s)`, which clears
  `s.first`, is accepted.

See also `honki-root-reference-result.md`, `honki-relative-store-root-identity.md`.

Fix: name a component by its owner and field (as
`honki/check/relresult.honk` `node_term` does), and root what is read
through a reference field at the component of what it names.
