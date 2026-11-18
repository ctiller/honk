# Global overflow cases point into their type annotations

`tests/coverage/syn_const_sub_overflow.honk` fixes its diagnostic at
16:16 and `tests/coverage/tce_global_init_overflow_reject.honk` at 15:16.
Both columns point to the `4` in `i64`, although the errors concern evaluating
an overflowing initializer, not its valid type annotation.

Their declarations use `let k: const i64 = ...`; the initializers start at
column 20 (`-` and `9223372036854775807`, respectively). The older
`const k: i64 = ...` spelling started its initializer at column 16. The
source spelling changed without moving either oracle.

`docs/design/07.2-diagnostics.md` counts columns from 1, and
`docs/rules/review.md` requires a rejection's column to land on the token
its message names. Both compilers reject these initializers for the expected
`Check::overflow`, at column 20. Fix: change both columns to 20, preserving
the programs, lines and overflow messages.
