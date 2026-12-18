# `honki` `pool_body` ignores `return` statements in pool member bodies

`docs/design/03.7-capability-instances.md` §3.7 specifies that a pool member
must return a parameter the handler owns or borrows, or a direct field of a
root struct the handler owns.

`honki/check/instances.honk` (`pool_body`) only inspects `Block.tail` and
`Dot`, ignoring `Return` statements in `Block.stmts`. Consequently `honki`
accepts and runs:

```honk
handler H(st: R&) for C { fn m() { return st.items; } }
```

printing `1` instead of rejecting the borrowed root struct's field.

Fix: inspect `Return` statements in `pool_body` with the same check as
`Block.tail`, and add a rejection case with a valid counterpart under
`tests/errors_tc/`.
