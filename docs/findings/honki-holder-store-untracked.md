# honki misses a view stored into a local holder through a nested function, an alias or a callee

`honki/check/heldfield.honk` and `honki/check/shrinks.honk` judge a
shrink against a local holder's recorded stores, but a store made by a
nested function capturing the holder, through a reference alias of it,
or by a callee passed it `excl` is not recorded. Language §5.1 rule 4
and §9.5 read-back rule 2 (`docs/design/language/09.5-writability.md`:
"tracks all stores into `C`", nested functions included) reject each;
`honki run` accepts and prints `122`, the byte pushed after the clear:

```honk
struct Walk { start: const u8[:], path: u8[>..] }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: "", path: [] };
    w.path.push(97);
    fn st() { w.start = w.path[..]; }
    st();
    w.path.clear(); w.path.push(122); print(f"{w.start[0]}");
}
import os;
```

Likewise `let r .= w; r.start = r.path[..];` in place of `st()`, and
`other(excl w); step(excl w);` with `other` storing `w.start = w.path[..]`
and `step` clearing `w.path` then reading `w.start`. Fix: record these
stores in the holder's records; add the cases under `tests/errors_tc/`.
