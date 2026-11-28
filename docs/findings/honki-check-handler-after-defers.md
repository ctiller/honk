# honki runs a Check or Abort member after the region's defers

`docs/design/03-effects-and-lowering.md` §3.1 runs an `effect` member's body
at the operation site and, on `unwind`, runs pending `defer` blocks "from the
operation site outward"; `docs/design/language/09.3-runtime-checks.md` sends a
failing check to the handler operation the same way. So in

```
fn get(k: i64) -> i64 { defer print("defer"); let xs: i64[1] = [1]; return xs[k]; }
// main: with Abort { effect abort(msg) { print("handler"); unwind 1 } } { get(args.len + 4) }
```

the spec prints `handler`, `defer`, `1`.

honki prints `defer`, `handler`, `1`: a check or abort leaving the region
runs the member after the region's deferred statements, as its own comment
says (`honki/run/effects.honk`, header and run_with, around lines 6-9 and
89-95). honkc's C and x64 builds print `handler`, `1`: the defer is skipped
(findings/unwind-skips-defers.md).

No acceptance case has a `defer` between a failing check or abort and its
handler. honki needs to run the member at the operation site.
