# Wrong capability argument in the named pool free case

`tests/stdlib/stdlib_slot_pool_named_free.honk` expects success but declares
`Indices<G: Numbers>` and constructs `Indices<Nodes>` at line 41. `Nodes`
has `items` and `pool`, not the `first_items` and `second_items` members
that the fields of `Indices` name; the literal's values instead name
`Numbers.first_items` and `Numbers.second_items`.

`docs/design/03.7-capability-instances.md` requires a capability argument to
match its bound. `docs/design/language/03.11-index-and-bound-types.md` makes
the capability and pool member part of an index type's identity. This
positive oracle therefore includes an invalid capability argument.

Both compilers currently reject an earlier `free_ref` call; that failure
does not validate this later literal. Change the argument to
`Indices<Numbers>` and review the corrected case before using its whole
program as evidence for a provenance repair. This finding does not settle
whether the earlier rejection is correct.
