# Named-field ordering case has the wrong accumulated output

`tests/typing/named_field_reorder_ok.honk` expects `10 1 2`, but its
`step(v)` computes `log = log * 10 + v`. With the fixed-size fields
written `b: step(1), a: step(2)`, left-to-right evaluation makes `log`
first 1 and then 12. `p.b` is 1 and `p.a` is 2.

`docs/design/language/02-lexical-structure.md` §2.5 and
`docs/design/language/04.2-construction-contexts.md` require this written
order for fixed-size named fields. The expected output must be `12 1 2`.
The compilers currently reject the reordered fields earlier; implementing
that syntax alone cannot satisfy the current oracle.
