# honki misses a loop holder's later store when the return builds a value from it

`honki/check/loopjudge.honk` (`loop_base`) re-judges at a loop's end only a
return or store whose value is a path of one variable, so a return of a
struct literal or call built from that variable is judged once, before
the store later in the body. Language §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`, Rebinding and
loops) makes `x.link` rooted at `b` at the return on the third pass;
honk0 and honkc reject at 8:21 ("returning a reference rooted in b, which
dies with this function"); honki accepts and prints `4.0`:

```honk
struct B { v: f64 }
struct N { v: f64, link: B? }
fn make() -> N {
    var b = B { v: 2.0 };
    var x = N { v: 1.0, link: null };
    for i in 3 {
        if i == 2 { return N { v: 4.0, link: x.link }; }
        x.link .= b;
    }
    return N { v: 0.0, link: null };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{make().v}"); }
import os;
```

`return id(x);` with `fn id(n: N) -> N { return n; }` is missed likewise.
Fix: re-judge every return and store that reads such a variable; add
this under `tests/errors_tc/`.
