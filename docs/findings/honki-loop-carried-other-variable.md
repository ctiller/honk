# honki misses what a loop's previous pass leaves through another variable

A loop body is checked under the state left by previous iterations
(language §9.2, Rebinding and loops). `honki/check/loopjudge.honk` judges a
return of `x` again with `x`'s state at the loop's end, but that state was
computed once, from `y` as it was on the first pass. honk0 and honkc reject
at 10:21; honki accepts, and `honki run` ends `honki: stuck`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn keep(n: N) -> N { return n; }
fn f() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    var y = N { v: 1.0, link: null };
    for i in 3 {
        x = keep(y);
        if i == 2 { return x; }
        y.link .= b;
    }
    return N { v: 0.0, link: null };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { let l = f().link; if l { print(f"{l.v}"); } }
import os;
```

Fix: check the body again under its end state until the roots stop
changing; add this under `tests/errors_tc/`.
