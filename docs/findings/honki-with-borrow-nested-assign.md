# honki misses a handler-borrowed local assigned whole by a nested function

`honki/check/frozen.honk` (`judge_with_assign`) rejects a whole assignment
of a local holding a resizable array inside the `with` region of a named
handler borrowing it (`tests/errors_tc/construct_use_format.honk`;
effects §3.7, `docs/design/03.7-capability-instances.md`; language §9.6).
It looks only at the region's own statements, so honki accepts:

```honk
capability Sz { fn size() -> i64; }
handler Sizer(G: u8[>..]&) for Sz { fn size() { G.len } }
program main(args: const u8[:][:]) / { Stdio, Foreign } { var G: u8[>..] = []; with Sizer(&G) {
    fn reset() { G = f"zz"; }
    reset();
    print(f"{Sz::size()}");
}}
import os;
```

Fix: judge the nested functions a call in the region reaches, as
`names_var` does for excl lends to a handler, and add this as a reject
case under `tests/errors_tc/`.
