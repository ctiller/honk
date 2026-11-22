# Reference checker judges only bounds checks under abortfree

Proofs §4.1 (`docs/design/04-proofs-and-lean-kernel.md`) specifies that
`verified(abortfree)` covers every language §9.3 `Check` (`index`, `range`,
`capacity`, `overflow`, `divide`, `convert`, `stack`), every contract
obligation, and any unhandled `Abort` (`abort()` included; builtins other
than `abort` are `abortfree`).

`honki/check/abortfree.honk` currently judges only `Check::index`, slice/`pop`/
`pop_n` `Check::range`, and push/append `Check::capacity`, accepting
`Check::overflow`, `Check::divide`, `Check::convert`, `Check::stack`, and
unhandled `Abort` (`abort()`). Fix `honki` to judge all §9.3 kinds and
unhandled `Abort`, bound accumulators in `tests/errors_tc/checkfree_callee.honk`
and `tests/errors_tc/checkfree_block.honk` so only the tested check fails, and
add acceptance cases for each kind.
