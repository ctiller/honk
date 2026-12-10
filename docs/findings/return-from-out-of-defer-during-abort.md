# A `return … from` out of a `defer` during an abort's unwind is not fatal

Language §6.6 rule 2 (`docs/design/language/06.6-defer.md`): an unwind
leaving a `defer` body while another unwind passes through it ends
execution as an unhandled `Abort` does. `return … from` is such an
unwind (§7.9):

```honk
fn f(n: i64) -> i64 / { Stdio } {
    fn bail() / { Stdio } { if n < 100 { return 5 from f; } }
    with Abort { effect abort(m) { unwind } } {
        defer { bail(); }
        if n == 0 { abort("x"); }
    }
    print("after");
    return 7;
}
```

`f(1)` then `f(0)`: honki prints `5`, then `honk runtime error: unwind
out of defer during unwind`. honkc prints `5` twice on every backend and
level: the abort's unwind ends and `f(0)` returns 5. This is the reverse of
`docs/findings/return-from-defer-abort-handled.md` (an abort out of a
`defer` during a `return … from`).
