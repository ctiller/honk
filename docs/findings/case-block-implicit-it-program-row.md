# `block_implicit_it_reject` fails earlier, on its program's row

`tests/errors_tc/block_implicit_it_reject.honk` expects the unbound `it`
error at 14:24, but its `program main(args: const u8[:][:]) {` writes no
row. `docs/design/language/11.3-programs.md` §11.3 requires a program to
write its row, and `tests/effects/entry_row_reject.honk` rejects the same
header at its `{` ("a program writes its effect row after `/`"), so
`honki` rejects this case there (13:36) and never reaches the block.

Fix: write `/ {}` (or the `{ Stdio, Foreign }` its neighbours use) after
the parameters, keeping the `it` oracle.
