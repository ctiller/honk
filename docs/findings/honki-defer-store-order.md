# honki judges a deferred store where the defer is written

A `defer` body runs at its block's exit (language §6.6), after the
statements following it. honki takes its store at the `defer` statement,
so a later whole assignment hides it. honk0 and honkc reject each at the
`return` (8:5, 14:21, §9.2); honki accepts them, and `honki run` ends `honki: stuck`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn twice<{F}>() { F(); F(); }
fn f() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    { defer x.link .= b; x = N { v: 5.0, link: null }; }
    return x;
}
fn g() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    for i in 3 {
        if i == 2 { return x; }
        defer twice() { x.link .= b; };
        x = N { v: 5.0, link: null };
    }
    return N { v: 0.0, link: null };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { let l = g().link; if l { print(f"{l.v}"); } }
import os;
```

`defer x.link .= b;` in `g` is accepted likewise. In `g`,
`honki/check/loopjudge.honk` `may_follow` places the block by its text, before
the reset. Fix: judge a deferred store at its block's exits; add these
under `tests/errors_tc/`.
