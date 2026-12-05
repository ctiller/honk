# Concise evidence and the contextual `use` statement

`docs/design/04.7-evidence-syntax.md` equates every named concise call with
the corresponding statement in braces. But
`docs/design/language/14.1-statements-and-expressions.md` makes a statement
starting with `use` inside evidence a witness statement, not a named call.

With `fn use(a: i64, b: i64) {}`, `assert true by use(1, 2);` parses in
both compilers' parsers. Its specified equivalent,
`assert true by { use(1, 2); };`, fails parsing at the comma: parentheses
contain one expression, not two. The reference parser accepts both forms,
disagreeing with the witness-statement grammar. Qualifying the name as
`n::use` avoids this discrepancy.

Decide whether concise evidence excludes unqualified `use` or preserves
its witness-statement interpretation; align the grammar and all parsers,
with rejection and valid-neighbour cases. Until then, the equivalence
claim does not cover unqualified `use`.
