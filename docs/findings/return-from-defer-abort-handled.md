# An abort out of a `defer` during a `return … from` is handled, not fatal

Language §6.6 rule 2: "An unwind that would leave a `defer` body while
another unwind is passing through it ends execution as an unhandled
`Abort` does", and `return … from` is such an unwind (§6.6, §7.9). honki
implements this (`honk runtime error: unwind out of defer during unwind`,
exit 70). honkc does not, for a `return … from`:

```honk
import os;
fn f(n: i64) -> i64 / { Stdio } {
    fn inner(m: i64) / { Stdio } {
        defer { abort("d"); }
        if m < 100 { return 5 from f; }
    }
    with Abort { effect abort(msg) { unwind } } {
        inner(n);
    }
    print("after");
    return 7;
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f(0)}"); }
```

honki exits 70. honkc prints `after` and `7` on every backend and level:
cg (`propagate_return`) and be/lower (`return_from`) set `gs_rf` only
after the `defer`s run, so the abort finds no return in flight and the
handler's `unwind` ends the region. Before the fix that set `gs_rf` after the
`defer`s in be/lower too, x64 and ir at -O0 printed `5`. The double-unwind
check honkc has for a handler's `unwind` (see
`tests/effects/check_unwind_defer_double_unwind_abort_ok.honk`) does not cover
`return … from`: the `defer`s it runs would need to know whether the return
is a source `return … from` or a plain `return` that the -O0 lowering
carries out of an outlined `with` region the same way. Only the plain
`return` may be cancelled.

Two more paths end the same way: honki exits 70, honkc prints `after` and
`7` on every backend and level, because a return passing on out through a
function or region has `gs_rf` held and cleared while that one's `defer`s
run (cg's `hold_rf`, be/lower's `propagate`):

* the `return … from` passes through an intermediate function whose
  `defer` aborts:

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

* a handler's `return … from` leaves a region whose `defer` aborts:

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

Before that hold, x64 and ir at -O0 printed `5` and `9`: the return was
neither cancelled nor fatal.
