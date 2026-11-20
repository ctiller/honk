# `honki` drops third+ branch owners on `let r: T& = if ... else if ... else ...`

`docs/design/language/09.2-roots-and-depth-check.md` (§9.2) requires a reference
initialized from a nested conditional to carry the roots of every branch.

`honki/check/stmt.honk:729` (and `honki/check/lend.honk:54,153`) still call
`branch_owners` (`honki/check/roots.honk:324`), which returns at most two roots.
As a result, `let r2: i64& = if c { b } else if a > 5 { a } else { d }; r .= r2;`
(with `d` in an inner block) exits 0 on `honki check` and prints `3` after `d`'s
block ends on `honki run`.

Fix: collect all branch owners (using `xroots` for 3+ roots on reference locals
and checking all branches in `lend_conflict`/`note_freeze`), and add a rejection
case.
