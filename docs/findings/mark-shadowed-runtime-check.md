# Does a mark see a shadowing `runtime_check`?

`docs/design/language/11.1-modules-and-globals.md` lets a declared
`runtime_check` hide the built-in in `by` blocks, and
`docs/design/04.7-evidence-syntax.md` says `⚠️` means `by runtime_check()`.
`honki` (`honki/syntax/ast.honk` `text`) resolves a mark through scope: with a
local `fn runtime_check()`, `need(1)⚠️` runs it.

Options: a mark always means the built-in, or it means the name in scope.
