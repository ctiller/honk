# honki accepts a nested handler in a global initializer while a pool index is live

`honki/check/globals.honk` judges an initializer's shrinks but not its
`with` regions (it marks its `poolfns` entry `-2`), so effects §3.7
(`docs/design/03.7-capability-instances.md`, Region scoping and identity)
goes unchecked there. `honki run` prints 5 for this program, which honk0
and honkc reject at 9:9 ("nested handler for Pool while i names the outer
pool and is still live"):

```honk
import os;
capability Pool { fn nodes() -> append i32[>..]&; }
handler Arena(nodes: append i32[>..]&) for Pool { fn nodes() { nodes } }
let g: i32 = {
    var a: i32[>..] = [1, 2, 3];
    var b: i32[>..] = [5];
    with Arena(a) {
        let i = 0 as (u32 in Pool.nodes);
        with Arena(b) { Pool::nodes()[i] }
    }
};
program main(args: const u8[:][:]) / { Stdio, Foreign } { print(f"{g}"); }
```

No case covers a `with` in an initializer.

Fix: judge an initializer's pool regions as a function body's, with a
reject case under `tests/effects/`.
