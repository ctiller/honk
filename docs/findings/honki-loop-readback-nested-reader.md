# honki misses a loop holder's read-out local used after the shrink only through a nested function

`honki/check/carried.honk` (`read_before`) counts a local read out of a
loop's holder before its overwrite only when the local is named after
the shrink directly. Language §5.1
(`docs/design/language/05.1-grow-only-arrays.md`, liveness: named
"directly or via a called nested function") makes `w` live at
`out.clear()` below, and rule 4 rejects it, as honk0 and honkc do;
`honki run` prints `x` then `ZZZZZZZZ`, the reused storage:

```honk
fn emit(out: excl u8[>..]&) {
    var words: (const u8[:])[>..] = ["x"];
    for i in 0..2 {
        let w = words[0];
        fn show() { print(f"{w}"); }
        words = [""];
        out.clear();
        out.append("ZZZZZZZZ");
        show();
        words[0] = out[..];
    }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var buf: u8[>..] = [];
    buf.append("abc");
    emit(excl buf);
}
import os;
```

The store may be a nested function's too:
`tests/errors_tc/shrink_copy_readback_loop_nested.honk` (`keep()`,
called after the shrink, stores `out[..]` into `h`, read as `s = h.s`
on the next pass) is accepted.

Fix: count a call after the shrink of a nested function naming the
local; add this under `tests/errors_tc/`.
