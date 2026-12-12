# The `--trust=verified` refusal and the `sorry` count: which is last

`docs/design/07.1-commands.md` has `build` and `run` under
`--trust=verified` check the program "and then" report an error.
`docs/design/07.2-diagnostics.md` has them end with `warning: <n> sorry`
"after every other diagnostic". For a program with a `sorry` these
disagree on the last line. `honkc build p.honk` and `honkc run
--trust=verified p.honk` print the `sorry` warning, then `warning: 1
sorry`, then `error: --trust=verified: ...`. `stderr` oracles are
unordered (`docs/rules/testing.md`), so no tool case fixes the order.

To decide: the refusal precedes the count (§7.2 as written; honkc
changes), or §7.2 excepts the refusal.
