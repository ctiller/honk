# 7. Tools

`honkc` is used through a command line (§7.1) and a language server (§7.4),
and Honk source is formatted by `honkfmt` (§7.7).
This section is that interface's contract, tested by tool cases
([testing.md](../rules/testing.md#tool-cases)); `honk0` implements the
subset in §7.6 with the same meaning. Where a choice is open, the interface
does what `cargo`, `rustc`, and `clang` users already expect. The commands
`lex`, `parse`, and `dump`, and `build`'s and `run`'s `--witness` and
`--witness-proofs`, are debugging aids, not contract: their output may
change freely.
