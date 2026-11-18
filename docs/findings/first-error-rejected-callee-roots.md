# Whether a call's roots come from a callee whose body is rejected

Tools §7.2 (`docs/design/07.2-diagnostics.md`) fixes the first error in
source order; language §9.2 roots a call's result where its callee's
returns are. Neither says whether a callee whose body has an error still
gives its result roots. honki (`honki/check/retroots.honk`) reads a failed
body's summary as far as checking got, so it is inconsistent:

```honk
struct Cell { v: i64 }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var kept: (const Cell&)[>..] = [];
    {
        let mine = Cell { v: 2 };
        kept.push(pick(mine));
    }
    print(f"{kept[0].v}");
}
fn pick(c: const Cell&) -> const Cell& { if c.v == 1 { return c; } let z: i64 = "bad"; return c; }
import os;
```

honki reports 6:19 (storing mine); honk0 and honkc report 10:81 (the
type error). With `pick`'s body `{ let z: i64 = "bad"; return c; }` all
three report the type error (10:55), though `pick` returns `c` either
way.

Options: (a) a callee's returns as written root its calls, so 6:19 is
first in both; (b) a call into a body with an error gives no root error,
so the type error is first in both.
