# honki run leaves an optional null after `.=` to a struct that links to itself

Language §3.8 (`docs/design/language/03.8-references.md`: `o .= &x`
rebinds to a reference, narrowing it). `honki check` accepts this, and
`honki run` prints `null` twice where `bound 4` is due:

```honk
struct Node { v: i64, left: Node? }
fn f(o: Node&) { var rr: Node? = null; rr .= o; if rr { print(f"bound {rr.v}"); } else { print("null"); } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var n = Node { v: 4, left: null };
    f(n);
    var rr: Node? = null; rr .= n; if rr { print(f"bound {rr.v}"); } else { print("null"); }
}
import os;
```

With `struct Node { v: i64 }` (no `left`), it prints `bound 4` twice.
Where in `honki/run/` the rebinding is lost is not traced. The program
needs a run case under `tests/` with that output.
