# honki misses a nested function's own-view store into a captured reference parameter

`honki/check/storesum.honk` (`store_from_at`) now roots a captured holder
in itself when a nested function stores a view of its resizable field
into it, but only when the holder is not a reference (`!s2.is_ref`).
Language §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`)
and §7.5 reject the clear below, as they reject the same store made
directly in `f` (which honki rejects); honk0 and honkc reject it at
`w.path.clear()`, and `honki run` prints `122`, the reused byte:

```honk
struct Walk { start: const u8[:], path: u8[>..] }
fn f(w: excl Walk&) {
    fn st() { w.start = w.path[..]; }
    st();
    w.path.clear(); w.path.push(122);
    print(f"{w.start[0]}");
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: "", path: [] };
    w.path.push(97);
    f(excl w);
}
import os;
```

Fix: record the self-store for a captured reference parameter too; add
this under `tests/errors_tc/`.
