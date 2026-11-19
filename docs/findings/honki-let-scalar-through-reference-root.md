# honki roots a scalar `let` read through a reference parameter at it

Language §3.8 makes `let x = p.d` (an `i64` field read through `p: path&`)
a copy of the scalar, and §9.2 roots `m[x].keys[0]` at `m`, so the store
below is within `m` and outlives nothing. The reference interpreter built
from `7c0a4dce` rejects 6:20 with "storing a reference rooted at m, which
does not outlive the destination (§9.2): grow is called with one rooted at
p" (`honki/check/roots.honk`); honk0 and honkc print `ab`:

```honk
import os;
struct node { keys: (const u8[:])[2] }
struct path { d: i64 = 0 }
fn grow(m: node[>..<]&, p: path&) {
    let x = p.d;
    m[1].keys[0] = m[x].keys[0];
}
fn put(m: node[>..<]&) {
    var p = path {};
    grow(m, p);
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var m: node[>..<] = [node { ["", ""] }, node { ["", ""] }];
    m[0].keys[0] = "ab";
    put(m);
    print(f"{m[1].keys[0]}");
}
```

`let x: i64 = p.d`, `var x = p.d` and `let x = copy(p.d)` are rejected the
same way; `var x = 0; x = p.d;` is accepted. `stdlib/btree.honk` keeps its
descent path inside the map for this reason. Fix: a binding of a scalar
copy takes no root from the place it was read through; add the program
above as an ok case.
