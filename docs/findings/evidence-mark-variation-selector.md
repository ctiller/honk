# Evidence marks and the emoji variation selector

`docs/design/04.7-evidence-syntax.md` spells the marks `⚠️` (U+26A0
U+FE0F) and `🎲` (U+1F3B2). Editors and fonts often add or drop the
variation selector U+FE0F. `docs/design/language/02-lexical-structure.md`
does not say whether `⚠` without U+FE0F, or `🎲` followed by U+FE0F, is the
same mark, another token, or an error.

Options: accept each mark with or without U+FE0F; or accept only the
spelling written in §4.7 and reject the other form.
