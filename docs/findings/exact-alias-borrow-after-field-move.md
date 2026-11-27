# honki rejects remaining field use through an exact alias after a tracked field move

Language §9.8 (`docs/design/language/09.8-linear-resources.md`) specifies that
an exact alias (`let alias = &pair`) in the owning context names `pair` for
disjoint field moves, so moving a tracked field through `pair` or any exact
alias leaves the remaining fields usable through `pair` and every exact alias
(while still counting as a live borrow for whole-value moves).

`honki/check/tbwalk.honk:413-428` (`do_move`, `s != via`) currently exempts
only the alias a move goes through, rejecting `let x = take(pair.first);
alias.second.value` and `take(alias.first); take(a2.second)`. Update `honki`
to allow all three forms and add ok cases under `tests/resources/`.
