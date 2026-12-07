# `by` after a contract without its `;`

`docs/design/language/14.1-statements-and-expressions.md` makes `by` before
the `;` of `requires` or `ensures` a parse error and gives `by` after "a
function contract's `decreases`" to that claim. The contract `;` is
optional (`docs/design/language/14-grammar.md`), so
`fn f() -> i64 ensures result > 0 by { ... }` derives once, as the
declaration's evidence, though main made `by` after `ensures` an error.
A `proof` declaration's `decreases n by {}` has several derivations, and
only a function's `decreases` is resolved.

Fix: make `by` directly after a `requires` or `ensures` expression a parse
error with or without `;`, and resolve `decreases ... by` for every
`contract`.
