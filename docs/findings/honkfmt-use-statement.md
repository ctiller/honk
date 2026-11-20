# honkfmt formats `use [e];` in a `by` block as indexing

Language §14.1
(`docs/design/language/14.1-statements-and-expressions.md`): `usestmt := "use" expr ";"`, "inside a `by` block, a
statement beginning with `use` is a `usestmt`". honkfmt does not know the
statement: it reads `use [1, 0, 1];` as indexing the identifier `use`
and writes `use[1, 0, 1];`. `use 17;` it leaves alone.

Both compilers (branch `proof-eval`) parse either spelling in a `by` block
as the `use` statement, so the meaning survives, but the canonical form
of a witness array reads as an index expression. Seen formatting
`honkc/proof/testdata/eval_use_ok.honk`.

Fix: honkfmt parses a `by` block's leading `use` as `usestmt` and keeps
the space.
