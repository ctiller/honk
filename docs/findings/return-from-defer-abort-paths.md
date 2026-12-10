# Two more paths where an abort out of a `defer` during a `return … from` is handled

As in `docs/findings/return-from-defer-abort-handled.md` (language §6.6
rule 2, `docs/design/language/06.6-defer.md`): honki
exits 70, honkc prints `after` and `7` on every backend and level, since a
return passing on out through a function or region has `gs_rf` held and
cleared while that one's `defer`s run (cg's `hold_rf`, be/lower's
`propagate`). Before that hold, x64 and ir at -O0 printed `5` and `9`.

The `return … from` passes through an intermediate function whose `defer`
aborts:

```honk
fn f(n: i64) -> i64 / { Stdio } {
    with Abort { effect abort(msg) { unwind } } {
        fn mid() / { Stdio } {
            defer { abort("d"); }
            fn inner() { if n < 100 { return 5 from f; } }
            inner();
        }
        mid();
    }
    print("after");
    return 7;
}
```

A handler's `return … from` leaves a region whose `defer` aborts:

```honk
capability E { effect e(); }
fn f(n: i64) -> i64 / { Stdio } {
    with Abort { effect abort(msg) { unwind } } {
        with E { effect e() { return 9 from f; } } {
            defer { abort("d"); }
            E::e();
        }
        print("after-inner");
    }
    print("after");
    return 7;
}
```
