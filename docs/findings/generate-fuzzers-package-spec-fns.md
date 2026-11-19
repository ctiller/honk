# Generated fuzzers miss a declared package's spec functions

`docs/design/07.1-commands.md` has `generate-fuzzers` write a
self-contained program. When the root package's spec functions call a
declared package's (`honkfmt/demand/fmt.honk`'s `residue` once called
`lex::is_blank` of `honkc/demand/lexer.honk`), the written program copies
the root's spec bodies but not the package's, and fails to build with
`unknown function: lex::is_blank`. `tests/tools/generate_fuzzers_package.honk`
checks only the command's output and the file written; no tool case builds
the written program. Add one whose package declares a spec function the
root's fuzzed proof calls, and an oracle that the written program builds
and runs (which the tool-case runner of `docs/rules/testing.md` cannot yet
express).
