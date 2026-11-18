# honki misses a view read out of a slice variable's element as an operand

`docs/design/language/05.1-grow-only-arrays.md` rule 1 forbids a live view
in an earlier operand of a shrink's statement. honki
(`honki/check/liveops.honk`, `held_kind` stops at an index of a slice)
accepts and runs, printing "ZZZ 0" from freed storage:

```honk
fn emit(out: excl u8[>..]&) {
    var words: (const u8[:])[>..] = ["x"];
    words[0] = out[..];
    let ws = words[..];
    show(ws[0], clr(excl out));
}
```

with `clr` clearing `out` and appending "ZZZZ", and `show(w: const u8[:],
n: i64)` printing both. `show(words[0], clr(excl out))` is rejected
(`tests/errors_tc/shrink_class_read_held_own.honk`).

Fix: treat an element of a slice variable as reading what the viewed
holder's stores hold; add the rejection case.
