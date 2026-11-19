# honki misses a callee's view of its holder's fixed storage stored into the holder

`honki/check/storeargs.honk` (`store_from_args`) records a callee storing
from its reference parameter into the same parameter on the caller's
holder only when the holder's type may view its own resizable elements
(`views_owned`). A view of a fixed part is never recorded, so honki
accepts:

```honk
struct W { buf: u8[4], v: u8[:] }
fn other(w: excl W&) { w.v = w.buf[..]; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var keep: u8[:] = [];
    {
        var w = W { buf: [1, 2, 3, 4], v: [] };
        other(excl w);
        keep = w.v;
    }
    print(f"{keep.len}");
}
import os;
```

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`)
rejects `keep = w.v`: `w.v` views `w`, which does not outlive `keep`.
With a field `refs: (i64&)[>..]` added to `W` honki accepts it too
(52ca4a557 rejected that form, since any type owning a resizable array
was recorded).

Fix: record such a self-store too (by the holder's type, or by what the
summary saw stored); add the program as a reject case.
