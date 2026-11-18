# honki rejects a loop holder emptied unconditionally inside a nested block

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, emptied
holders) frees a holder emptied "along all paths to the shrink". Below,
`{ words = [""]; }` runs on every pass before `out.clear()`, so what the
previous pass stored is gone; honk0 and honkc accept it, but `honki
check` rejects it (`cannot clear out while words is in scope: a
reference into it is stored there at 8:9, which the next iteration
reaches`; `honki/check/carried.honk`, `loop_carried`, records the carried store). Without
the braces it accepts it:

```honk
fn emit(out: excl u8[>..]&) {
    var words: (const u8[:])[>..] = ["x", "y"];
    for i in 0..2 {
        { words = [""]; }
        out.clear();
        out.append("ZZZZZZZZ");
        print(f"{words[0]}");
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

Fix: find the emptying along every path, nested blocks included; add
this under `tests/lifetimes/`.
