# honki's runner passes a rejection whose diagnostic only contains the case's message

`honki/driver/suite.honk` passes a rejection case when the diagnostic
"contains" its `message` (`contains(msg, ...)`), citing testing.md. But
`docs/rules/testing.md` says only that rejection cases "declare
`counterpart` ... along with `phase`, `line`, `column`, and `message` in
frontmatter, requiring the valid counterpart to compile and the invalid
input to exit 1 with an appropriate diagnostic"; it says "containing" only
of `warnings` ("each message containing its text") and of `stderr` lines
("must match somewhere in stderr"). So a diagnostic with any extra text
around the expected message passes: a branch that left a debug suffix
(" ARG false 14 ...") on honki's grow-shrink store errors passed every
affected case's `message` check.

The cases rely on the substring reading: most `message` keys omit the
"(§5.1)"-style suffix or the clause after a colon that honki and the
compilers print.

Options (not picked): state in testing.md that `message` is a substring
of the diagnostic (and the runners keep matching that way); or require
the diagnostic to start with it, or to equal it up to a trailing
" (§...)" reference, and update the cases' `message` keys to match.
