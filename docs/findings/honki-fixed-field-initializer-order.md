# Reference construction retains the old fixed-field ordering rule

`docs/design/language/02-lexical-structure.md` §2.5 and
`docs/design/language/04.2-construction-contexts.md` §4.2 permit fixed-size
named fields in arbitrary order and require their written evaluation order.
`tests/typing/named_field_reorder_ok.honk` makes the difference observable:
`Pair { b: step(1), a: step(2) }` must print `12 1 2`.

Source inspection contradicts that contract in two reference components:

* `honki/check/literals.honk`'s `check_init_order` allows inversions only when
  all supplied initializers are plain names, literals or selected unchecked
  casts; the calls in the reviewed case do not qualify.
* `honki/run/eval.honk`'s `fill_fields` iterates declaration fields and
  evaluates the matching supplied initializer within that loop, so accepting
  the case without changing evaluation would still reverse its calls.

Update both reference checking and execution to accept fixed-offset field
inversions and construct them in written order, retaining declaration order
for variable-size fields and fields whose offsets depend on them. Resolve
omitted-default interleaving separately
(`docs/findings/fixed-field-default-interleaving.md`). These are source
observations, not claims of an executed reference-checker result.
