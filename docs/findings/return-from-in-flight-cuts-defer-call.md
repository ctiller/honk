# A `defer` run after a handler's `return … from` is cut short by a call

Language §6.6, §7.9: a `defer` runs to its end as a `return … from`
leaves its region. honkc stops it at a call to a function that may
`return … from` the same function, as if that call had returned from it:

```honk
fn f(n: i64) -> i64 / { Stdio } {
    fn h(k: i64) -> i64 / { Stdio } {
        if k > 1000 { return 99 from f; }
        if k > 0 { return h(k - 1) + 1; }
        return 1;
    }
    with Abort { effect abort(m) { return 40 from f; } } {
        defer { let y = h(n); print(f"d {y}"); }
        if n < 100 { abort("x"); }
    }
    return 7;
}
```

`f(2)`: honki prints `d 3` then `40`; honkc prints only `40` on every
backend and level. The handler's return is in flight in `gs_rf` while
the `defer` runs, and the check after `h`'s call reads it as `h`'s own.
`propagate` and `hold_rf` clear `gs_rf` around a passing return's
`defer`s (`docs/findings/return-from-defer-abort-handled.md`); the
handler's path does not.
