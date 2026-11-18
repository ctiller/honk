# Reference checker rejects pure calls in reordered fixed-size struct fields

`docs/design/language/02-lexical-structure.md` §2.5 and
`docs/design/language/04.2-construction-contexts.md` §4.2 form a construction
DAG for struct and variant fields and allow fixed-size named fields out of
declaration order when the inverted initializers and any omitted defaults
between them are pure and check-free (`tests/typing/named_field_reorder_ok.honk`).

`honki/check/literals.honk`'s `check_init_order` and `honki/check/expr.honk`'s
`plain` still require every supplied initializer in an out-of-order literal to
be a plain identifier, literal, or selected unchecked cast (rejecting pure calls
such as `step(1)` in `tests/typing/named_field_reorder_ok.honk`, while treating
`FStr` as unconditionally plain and ignoring omitted defaults declared between
inverted fields).
