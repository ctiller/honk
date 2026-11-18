# Is an exact alias a borrow outliving a move of its owner's field?

`docs/design/language/09.8-linear-resources.md` says `let alias = &a`
names `a`, and that after a non-local move any later use of a borrow of
`a` is an error. `tests/resources/borrowed_field_alias_ok.honk` accepts
`take(alias.first) + take(alias.second)`, a use of `alias` after
`pair.first` moved. honki (`honki/check/linear.honk`, `note_move`) now
exempts only the alias a move goes through, so with
`let alias = &pair;` (owner `pair`, two tracked fields):

* `let x = take(alias.first); print(f"{x + alias.second.value}");` is accepted;
* `let x = take(pair.first); print(f"{x + alias.second.value}");` is
  rejected, "cannot move tracked value pair while borrowed by alias";
* with `let a2 = &pair;` too, `take(alias.first)` then `take(a2.second)`
  is rejected, "... while borrowed by a2".

If `alias` names `pair`, the three are the same program. Options: (a) an
exact alias in the owning context is the owner's name, not a borrow, so
all three are valid; (b) it is a borrow except for moves through it
(honki at `7160f77b`), stated in §9.8; (c) it is always a borrow, and
`borrowed_field_alias_ok.honk` becomes a rejection.
