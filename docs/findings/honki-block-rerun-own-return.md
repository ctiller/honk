# honki misses a block's return of what its own earlier run bound

A block runs where the call it is given to runs (language §7.6), so one
called twice is checked under the state its first run leaves (language §9.2,
Rebinding and loops). `honki/check/captstore.honk` (`home_judged`) looks only
at the declaring function's returns, not the block's own. honk0 and honkc
reject at 8:27 ("returning a reference rooted in b"); honki accepts and
prints `1.0`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn twice<{F}>() { F(); F(); }
fn f() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    var n = 0;
    twice() { if n == 1 { return x; } x.link .= b; n++; };
    return N { v: 0.0, link: null };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{f().v}"); }
import os;
```

Fix: judge a block's own returns and stores again after its stores; add
this under `tests/errors_tc/`.
