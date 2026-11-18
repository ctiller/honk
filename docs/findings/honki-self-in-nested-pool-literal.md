# honki rejects `self` in a literal nested in a pool push

`docs/design/language/03.9-relative-references.md` (§3.9): `self` "In `in
pool` fields, valid only when constructing directly within `pool`
(`push`, `append`, or element assignment)", and resize fills are copies.
`tests/errors_tc/resize_fill_pool_self_nested.honk` pushes a `Pair`
literal whose field is a `Node { .., self }` literal into the pool (line
17), and expects the rejection at the `.resize` fill (20:66).

`honki check` rejects at 17:61 ("self initializes Node<Pools>&<u32 in
Pools.pool> only in a literal being built inside Pools.pool ..."):
`honki/check/instances.honk` (`self_in_pool`) accepts only a literal that
is itself the push's argument.

Whether "directly" admits a literal nested in the pushed one is the open
point; if it does, `self_in_pool` should judge the outermost literal
being built, and the case stands; if not, the case's line 17 is the
error.
