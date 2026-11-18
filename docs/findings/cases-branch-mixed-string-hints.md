# Mixed literal and interpolated branches: unsettled verdict, hint messages

`tests/errors_tc/branch_mixed_string_owned_hint.honk` rejects
`let text = if n == 0 { "none" } else { f"count {n}" };` at the
interpolated branch, and `tests/errors_tc/branch_mixed_string_argument_hint.honk`
rejects `take(if n > 0 { f"count {n}" } else { "none" })` with `take`
taking `const u8[:]`. Both expect "for byte-string branches (including
mixed literals and builders), declare an explicitly owned result", a fix
hint no spec text words.

`docs/design/language/06.4-control-expressions.md` §6.4: rule 1, "Literal
branches adapt to companion branches"; rule 7 joins as a slice "when at
least one branch is a slice or when usage requires a slice", its example
joining `"none"` with `item.name` as `const u8[:]`.
`docs/design/language/03.7-strings.md` makes a string literal "directly
usable as `const u8[:]`" and `f"..."` a fresh `u8[>..]`. Whether a literal
branch counts as a slice for rule 7 is unstated; if it does, the first
program views a temporary of its branch and is an error, and if rule 1
applies it is an owned `u8[>..]` and valid.

Evidence: `honki check` exits 0 on the first (`honki run` prints
`count 3`); on the second it reports at the case's position (15:21) "the
block's value is a slice rooted at a temporary, which does not outlive
it". `docs/findings/case-owned-join-branch-temporary.md` asks the
neighbouring question for an owned destination.

Fix: settle whether a string literal branch is a slice under rule 7 (the
first case is an error, or becomes an ok case); give both cases a message
naming the rule's reason (a view of a temporary that does not outlive its
branch) rather than a hint.
