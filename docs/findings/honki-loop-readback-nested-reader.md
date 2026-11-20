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
on the next pass) is accepted. There `out` is a captured `excl`
reference parameter, and `honki/check/storesum.honk` (`store_from_at`,
through `captured`) records no store for a captured reference binding:
without a loop, `keep(); out.clear(); print(f"{h.s}");` in the same
`emit` is accepted too, while `h.s = out[..];` in place of `keep();` is
rejected. When the call is judged, the nested body is not yet checked,
so its free names have no resolution to read; resolving `out` there by
declaration (the snapshot where `keep` is declared, unless its body
declares the name) is what the store record needs.

Fix: record a nested function's store of a view of a captured
reference to an array as one into what the reference names; count a
call after the shrink of a nested function naming the local; add both
under `tests/errors_tc/`.
