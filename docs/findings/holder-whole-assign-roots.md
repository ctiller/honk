# Whether a holder's whole assignment drops the roots its fields were given is unstated

`docs/design/language/09.2-roots-and-depth-check.md` says a loop body is
checked under the state previous iterations leave, and "reference fields
that were only ever `null` return freely", but not whether `x = N { v: 1.0,
link: null }` after `x.link .= b` leaves `x` rooted in `b` for a return or
store. §5.1's emptied holders answer it for shrinks only. honki drops the
root (`x.link .= b; x = N { v: 5.0, link: null }; return x;` is accepted);
honk0 and honkc keep it and reject. `tests/lifetimes/loop_assign_fresh.honk`,
`loop_inner_store_reset.honk` and `funval_loop_reset.honk` depend on
dropping, and list honk0 and honkc as lag.

Options: a whole assignment replaces the roots on its paths, or a holder
keeps every root its fields were ever given. Related:
`docs/findings/rebinding-replaces-roots.md` (the same for `.=`).
