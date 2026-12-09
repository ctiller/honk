# Does a call's evidence cover `Check::stack`?

`docs/design/language/09.3-runtime-checks.md` makes runtime checks
"static obligations in the evidence hierarchy" and lists `Check::stack`
among them: a call re-entering a recursive cycle when the native stack
could not hold another activation. `docs/design/language/07.8-recursion.md`
keeps that check on every such call unless a `proven` bound removes it.
`docs/design/04.8-evidence-scope.md` gives a call's evidence its
`requires` and its operands, and does not mention the stack check.

```honk
fn r(n: u64) -> u64 {
    if n == 0 { return 0; }
    let m = n >> 1;   // (a shift raises nothing, language §6.2)
    return r(m)⚠️;
}
```

- `honki`, `honkc` and `honk0` reject the mark as covering nothing.

Options:

1. A call that re-enters its cycle has `Check::stack` as an obligation,
   so its evidence covers it: the mark is no error, and
   `runtime_check()` keeps the check.
2. `Check::stack` is no call's obligation: the mark covers nothing and
   is an error.
