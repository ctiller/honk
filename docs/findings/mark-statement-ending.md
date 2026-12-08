# Whether a mark ends a statement

`docs/design/language/02-lexical-structure.md` §2.3 needs no `;` after an
expression with `by` evidence, and `docs/design/04.7-evidence-syntax.md` says
`⚠️` means `by runtime_check()`; yet its `a[i]⚠️ = a[i + 1]⚠️;` needs a
marked expression to continue. `honki` rejects `need(3)⚠️` followed by a
statement on the next line, and accepts `need(3) by runtime_check()` there.
`tests/proofs/evidence_mark_ok.honk` claims a mark ends no statement, but its
oracle can't tell.

Options: state that a mark ends no statement and add a reject case, or the
opposite.
