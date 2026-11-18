# A copy of an emptied field read after a shrink is held against it

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, emptied
holders) treats `w.start`, overwritten with `""`, as free of references
into `w.path` until a store or a call that may store intervenes. Its value
copied into `k` after that is the empty string, yet `honki check` rejects
this with `cannot clear w while k is still used: it may hold a reference
or slice into it` (honk0 alike; main's honki too):

```honk
struct Walk { start: const u8[:], path: u8[>..] }
fn step(w: excl Walk&) {
    w.start = "";
    let k = w.start;
    w.path.clear();
    print(f"{w.start.len}{k.len}");
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: "", path: [] };
    w.path.push(97);
    w.start = w.path[..];
    step(excl w);
}
import os;
```

Without the read of `k` after the clear it is accepted
(`tests/lifetimes/emptied_field_copied_between.honk`). `honki/check/shrinks.honk`
(`find_holders`) counts k, rooted in w, as a holder whatever value it was
given. The spec says what an emptied slot holds, not what a copy of it
holds: open whether such a copy is reference-free (§5.1 emptied holders)
or a view read out of w that may point into the caller's storage behind it,
as honk0's message says. If reference-free: root a copy of an emptied
slot nowhere, and add this as an ok case.
