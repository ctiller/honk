# Whether a later `.=` drops the roots of an earlier one is unstated

`docs/design/language/09.2-roots-and-depth-check.md` says rebinding leaves a
variable "inexact across distinct roots" and merged `.=` values take the
union; `docs/design/language/05.1-grow-only-arrays.md` rule 3 counts a `var`
reference "that same-depth rebinding could target into the array". Neither
says whether `r .= o[0];` after `if c { r .= q[0]; }` leaves `r` rooted in
`q` at a later `q.clear()`. honk0 rejects. `honki` accepts it after a
single-level `if` or a two-arm `match`, but rejects it after a nested `if`
or a three-arm `match`: `honki/check/roots.honk` `join_roots` now keeps
those paths' roots among a reference's records, which the later `.=` does
not clear. honki before that change accepted all four forms, so its
verdict on the nested forms changed while the point is open.

Options: a rebinding replaces the roots on its paths (flow-sensitive), or a
reference variable keeps every root it was ever bound to.
