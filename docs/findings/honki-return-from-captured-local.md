# honki lets a long-distance return carry a captured local of its target

`docs/design/language/07.9-return-from.md` (§7.9) checks `E` of
`return E from f` "against `R` as a returned value is", and
`docs/design/language/09.2-roots-and-depth-check.md` (Return) forbids a
returned reference rooted in the function's own storage. `honki check`
accepts, and `honki run` ends "honki: stuck" on:

```honk
fn h<{F}>(p: i64&, q: i64&) { F(p, q); }
fn outer(a: i64&, b: i64&, c: bool) -> const i64& {
    var l = 3;
    h(a, b) { x, y => return l from outer; };
    return a;
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a = 1;
    var b = 2;
    print(f"{outer(a, b, false)}");
}
import os;
```

`honki/check/extent.honk` (`carried_leaves`, `carries_static`) reads the
block's captured `l` through `root()`, which roots a captured variable at
static data, so nothing is carried out of a frame. A reject case is
needed. Fix: root a captured leaf at what it names (`owner()`): accept
only static data or a reference parameter's pointee of `f`.
