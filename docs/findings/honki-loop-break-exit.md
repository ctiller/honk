# honki drops a loop's break exits from what the loop leaves

A loop's exit is reached by `break` too, with what the body held there
(language §9.2, Rebinding and loops). honki takes only the body's end, so
a reset after the `break` hides the store before it. honk0 and honkc reject
at 7:5 ("returning a reference rooted in b"); honki accepts, and `honki run`
ends `honki: stuck`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn f() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    for j in 2 { x.link .= b; if j == 0 { break; } x = N { v: 5.0, link: null }; }
    return x;
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { let l = f().link; if l { print(f"{l.v}"); } }
import os;
```

The same in an outer loop (`for i in 2 { for j in 2 { if i == 1 { return x; }
x.link .= b; if j == 0 { break; } x = ...; } }`) is accepted, with the store
direct or in a block (`twice() { x.link .= b; };`): `honki/check/loopjudge.honk`
`may_follow` counts a reset after the block on the way around the innermost
loop although a `break` skips it into the outer one.

Fix: join break exits into the state after a loop; in `may_follow`, let a
`break` as well as a `continue` skip the reset. Add these under
`tests/errors_tc/`.
