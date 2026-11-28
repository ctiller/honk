# Is a failing check whose handler re-enters the cycle a "call into the cycle"?

`docs/design/language/07.8-recursion.md` ("Non-fixed local and temporary
restrictions"): "No function in a recursive cycle may call into the cycle
while one of its non-fixed local variables or statement temporaries is
live." It does not say whether a failing check counts as such a call when
the handler member it invokes (`docs/design/03.3-check-effect.md`; effects
§3.1) calls back into the cycle.

```
fn k(z: i64) -> i64 {
    return with Check { effect index(i: i64, len: i64) { let r = f(0); unwind r + 1000 } /* others unwind -2 */ }
        { var ys: i64[>..] = []; ys.push(1); let xs: i64[1] = [1]; xs[z + 5] + ys[0] + 1000 };
}
fn f(n: i64) -> i64 {
    if n == 0 { let xs: i64[1] = [1]; return xs[n + 5]; }
    with Check { effect index(i: i64, len: i64) { return 100 from f; } /* others return -2 from f */ }
        { return k(n) + 1; }
}
// main: print(f"{f(1)}")
```

`ys` (non-fixed) is live at the failing `xs[z + 5]`, whose Check member
calls `f(0)`, in k's cycle. `honki run` prints `100`. honkc (main
8db7b8a63) rejects the program, but for a different reason: its own catch
lowering's local `__caught_1` (findings/honkc-catch-message-local-in-cycle.md).

Question: does 07.8's rule apply at a check site (or any operation site)
whose handler member re-enters the cycle, making this program a compile
error, or only at calls the program writes? Today's honkc sees the
region owner → member edge, because le's catch lowering calls the member
from the owner's body, and honkc/le/EFFECTS.md §3.1 keeps that edge (not a
check-site edge) in tc's cycle set until this is answered.
