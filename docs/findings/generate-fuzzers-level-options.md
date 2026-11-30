# generate-fuzzers and -O, --trust, --debug

`docs/design/07.1-commands.md` lists `-O0`/`-O1`/`-O2`, `--trust` and
`--debug` among the options with no command restriction, and gives
defaults only for `build`, `run` and `test`. `generate-fuzzers` (same
table) writes a Honk source program; it compiles nothing
(`honkc/driver/cli_fuzz.honk`: the files are parsed and the program
text is written), so there is no optimization, pass or debug info for
these options to govern. Today honkc accepts them there and they change
nothing.

Unclear: whether they are usage errors for `generate-fuzzers` (and for
`check`, `obligations`, `lex`, `parse`, `dump`, which compile nothing
either), or whether the written program should carry them (it is "built
by honk0", `docs/design/06-bootstrap-roadmap.md`, which has no such
options). honkc keeps accepting them unchanged until the spec says.
