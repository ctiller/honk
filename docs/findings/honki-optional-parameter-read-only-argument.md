# honki lets a `T?` parameter write through read-only storage

`docs/design/language/09.5-writability.md` (§9.5): `const` is transitive,
a parameter written without `const` specializes to the caller's
constness, "mutating a read-only argument fails compilation for that
specialization". A `T?` is a `T&?` (§3.8). `honki run` accepts both of
these and prints `9`, the write landing in read-only storage:

```honk
import os;
struct C { k: i64 }
fn gw(r: C&?) { if r { r.k = 9; } }
fn h(s: const C[:]) -> i64 { gw(s[0]); return 0; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var s: C[2] = [C { k: 1 }, C { k: 2 }];
    let z = h(s);
    print(f"{s[0].k}");
}
```

and, in `main`, `let t: const C[2] = [..]; gw(t[0]); print(f"{t[0].k}");`.
`let m: C&? = t[0];` is rejected ("storing a read-only reference of type
const C& in a slot of type C?"), and a `C&` parameter is judged at its
calls (`honki/check/constness.honk`), but storage given to an optional
parameter is not. Fix: judge it as a `T&` parameter's argument; then a
case each for the write (reject) and a read-only use (ok).
