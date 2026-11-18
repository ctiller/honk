# honki misses a view a callee stores into the holder it was lent, of the holder's own storage

`honki/check/storesum.honk` (`store_from_args`) carries a callee's
stores over to its caller's holders, but skips a parameter storing from
itself (`s == d`), so a callee storing a view of its parameter's own
resizable field into another field of it leaves the caller's holder
without that record. Language §5.1 rule 4 and §9.5 read-back rule 2
(`docs/design/language/09.5-writability.md`: "tracks all stores into
`C`") reject the second call; `honki run` accepts and prints `122`, the
byte pushed after the clear:

```honk
struct Walk { start: const u8[:], path: u8[>..] }
fn other(w: excl Walk&) { w.start = w.path[..]; }
fn step(w: excl Walk&) { w.path.clear(); w.path.push(122); print(f"{w.start[0]}"); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var w = Walk { start: "", path: [] };
    w.path.push(97);
    other(excl w);
    step(excl w);
}
import os;
```

The nested-function and alias variants this finding first recorded are
rejected now (`tests/errors_tc/nested_store_own_view.honk`). Fix: let
the summary record a self-store of the parameter's resizable part (its
masks cannot tell `w.start = w.path[..]` from `w.start = w.start`), and
add the case under `tests/errors_tc/`.
