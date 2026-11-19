# honki takes a call reading the holder as a fresh value

`honki/check/loopjudge.honk` (`reset_in`, `view_free`) stops judging a loop
body's return again with what the previous pass left when `x = v` comes
first and `v` names no variable holding a view. A nested function that
reads `x` is named by no variable in `v`, so `x = rebuild()` keeps the
previous pass's `x.link` though honki counts it gone (language §7.5, §9.2
Rebinding and loops). honk0 and honkc reject at 9:21 ("returning a reference rooted in x"); honki accepts, and
`honki run` ends `honki: stuck`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn f() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    fn rebuild() -> N { return N { v: 1.0, link: x.link }; }
    for i in 3 {
        x = rebuild();
        if i == 2 { return x; }
        x.link .= b;
    }
    return N { v: 0.0, link: null };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { let l = f().link; if l { print(f"{l.v}"); } }
import os;
```

Fix: count a call of a nested function or block capturing the variable
as reading it; add this under `tests/errors_tc/`.
