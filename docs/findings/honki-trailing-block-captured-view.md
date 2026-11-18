# honki accepts a view a trailing block reads while its call shrinks the target

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): at an excl
use "no other borrow whose target overlaps it ... may be live", and §5.1
counts a variable named by a called block as live. `honki run` accepts
this and prints `1 9`, `v[0]` reading the element pushed after the clear:

```honk
fn each<{F}>(xs: excl i64[>..]&) { xs.clear(); xs.push(9); F(xs.len); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var items: i64[>..] = [1, 2, 3];
    let v = items[..];
    each(excl items) { n => print(f"{n} {v[0]}"); };
}
import os;
```

The same with the view in a disjoint sibling field (`s.v = s.items[..]`,
block reading `s.v[0]` while `s.items` is lent excl) is accepted too,
though `honki/check/frozen.honk` now passes over siblings only as
not frozen. Fix: count a trailing block's captured views as live across
the call's excl lends (`honki/check/lend.honk`); add the case.
