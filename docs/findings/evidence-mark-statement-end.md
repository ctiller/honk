# Whether a mark ends a statement

`docs/design/language/02-lexical-structure.md` §2.3 makes an expression with
`by` evidence a block-ended statement, and
`docs/design/04.7-evidence-syntax.md` says `⚠️` means `by runtime_check()`.
Together they make `{ f()⚠️ g(); }` valid and `x⚠️ + y;` two statements,
which would also break §4.7's `a[i]⚠️ = a[i + 1]⚠️;`. The grammar in
`docs/design/language/14.1-statements-and-expressions.md` derives each with
one tree.

Fix: state in §2.3 or §4.7 that a mark does not end a statement.
