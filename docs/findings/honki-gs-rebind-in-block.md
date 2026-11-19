# honki misses a captured variable rebound into a grow-shrink array by a block

Language §5.2: a reference into a grow-shrink array's elements is never
stored, judged "at each call of a nested function". `honki/check/rebind.honk`
marks a variable rebound into such elements only where the rebinding is
written in its own function, so one a block or nested function rebinds is
stored freely. honk0 and honkc reject at 9:12; honki accepts and prints `9`,
a later element read through `k.c` after the clear:

```honk
fn twice<{F}>() { F(); F(); }
struct Cell { v: i64 }
struct Keep { c: Cell&? }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var spare: Cell[>..<] = [Cell { v: 3 }];
    var k = Keep { c: null };
    var r: Cell? = null;
    twice() { r .= spare[0]; };
    k.c .= r;
    r .= null;
    spare.clear();
    spare.push(Cell { v: 9 });
    let c = k.c;
    if c { print(f"{c.v}"); }
}
import os;
```

With `fn g() { r .= spare[0]; } g();` in place of the block, honki rejects
only at the clear (§5.1), not at the store. Fix: mark the variable at the
call; add both under `tests/errors_tc/`.
