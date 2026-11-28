# Does "any function a member body calls" reach a fresh `f` it starts?

`docs/design/03.4-handler-scope.md` and `docs/design/language/07.9-return-from.md`
("Static extent check") send a `return … from f` in a member body, "or in
any function a member body calls", to the innermost `f` active outside
that handler's `with`. Language §7.5 and §7.9 make a nested function's
`return … from f` lexical: it returns from the `f` activation the nested
function belongs to.

When a member calls `f` itself, and that new activation's nested `g` does
`return … from f`, the two rules disagree:

```
capability C { effect op() -> i64; }
fn f(n: i64) -> i64 / { C } {
    fn g() -> i64 { return 5 from f; }
    if n == 1 { return g(); }        // a fresh f, started by the member
    return with C { effect op() { resume f(1) + 10 } } { C::op() + 100 };
}
// main: print(f"{f(0)}")
```

- **Lexical reading.** g returns from the f(1) that the member started,
  which lies inside the `with`. f(1) is 5, the member resumes 15, and f(0)
  is 115.
- **03.4 reading.** g is reached from a function the member body calls, so
  the return goes to the innermost f outside the `with`, which is f(0).
  f(0) is 5.

honki and honkc (C, main 8db7b8a63) print `115`, the lexical reading; f(0)
runs under `with C { effect op() { resume 1 } }`.

Question: does the 03.4 rule cover returns whose own lexical `f` activation
started inside the member (115), or every return reached from the member
(5)? honkc/le/EFFECTS.md §3.2 gives such a return token 0 ("the nearest
f"), which lands at f(1), until this is answered.
