# Two global-overflow cases point into the type, not the initializer

`tests/coverage/syn_const_sub_overflow.honk` (16:16) and
`tests/coverage/tce_global_init_overflow_reject.honk` (15:16) expect
`evaluating the initializer of k fails Check::overflow` at column 16 of
`let k: const i64 = ...;`, which is the `4` of `i64`. Before 3ae6a6d9 the
line read `const k: i64 = ...;`, where column 16 is the initializer's first
character; the rewrite to `let k: const i64` moved the initializer to
column 20 and left the column.

`honki` reports at the initializer (column 20). No text in
`docs/design/language/11.1-modules-and-globals.md` places the diagnostic
elsewhere.

Fix: `column: 20` in both cases (the initializer, as before the rewrite).
