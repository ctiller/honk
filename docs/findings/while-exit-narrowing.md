# Whether a `while` narrows an optional past its false exit

`docs/design/language/06.4-control-expressions.md` §6.4 makes the state
after a construct the confluence of its exits, "termination of a `while`
loop on a false condition" among them, and `docs/design/language/03.8-references.md`
§3.8 lists `while` among the narrowing forms. With

```honk
fn f(o: i64?) -> i64 {
    while o == null { return 0; }
    return o + 1;
}
```

the only exit is the condition false, `o != null`, yet `honki`
(`honki/check/`) rejects `o + 1` with "operator + cannot be applied to
i64? and i64" (honk0 likewise). §3.8 says only that the optional narrows
"within the guarded scope", which may exclude the code after the loop.

Fix (undecided): say whether a `while`'s false exit narrows what follows
(then accept `f`, printing `0 5` for `f(null)`, `f(4)`), or that only the
body is narrowed; add a case either way.
