# `return by` is a parse error only in `honki`

In `docs/design/language/14.1-statements-and-expressions.md`, a bare `return`
is an `expr` (`control` → `jumps`), and `proofexpr := expr "by" evidence`
admits `return by { ... }`. `docs/design/04.8-evidence-scope.md` rejects it
only as covering nothing. `honki/syntax/parse_expr.honk` and
`tests/proofs/return_by_reject.honk` make it a parse error ("found 'by'");
`break by {..}` gets the same treatment.

Options: §14.1 says a jump takes no `by` (parse), or the case takes the phase
of the covers-nothing error.
