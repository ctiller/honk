# honki misses a view stored through a reference a struct value holds

`honki/check/heldfield.honk` (`arg_reaches`) and the holder tracking in
`honki/check/roots.honk` do not follow a store made through a reference
field of a struct passed by value. Language §5.1
(`docs/design/language/05.1-grow-only-arrays.md`, rule 4) forbids the read
after the clear; `honki run` accepts this and prints `zzz`, the reused storage:

```honk
struct S { r: const u8[:] }
struct H { sr: S& }
fn set(h: H, v: const u8[:]) { h.sr.r = v; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: u8[>..] = [];
    a.append("abc");
    var s = S { r: "" };
    let hh = H { sr: s };
    set(hh, a[..]);
    a.clear();
    a.append("zzz");
    print(f"{s.r}");
}
import os;
```

Fix: a call passed a value holding a reference rooted in a local stores
into that local what its view arguments name; add this under
`tests/errors_tc/`.
