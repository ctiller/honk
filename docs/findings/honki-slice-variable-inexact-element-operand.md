# honki misses an element of a slice variable viewing either of two holders as an operand

`docs/design/language/05.1-grow-only-arrays.md` rule 1, with
`docs/design/language/09.2-roots-and-depth-check.md` merged values, rejects
`show(ws[0], clr(excl out))` below, as honk0 does. `honki run` accepts it
and prints `ZZZ 0` from the cleared storage:

```honk
fn clr(out: excl u8[>..]&) -> i64 { out.clear(); out.append("ZZZZ"); return 0; }
fn show(w: const u8[:], n: i64) { print(f"{w} {n}"); }
fn emit(out: excl u8[>..]&, c: bool) {
    var words: (const u8[:])[>..] = ["x"];
    var other: (const u8[:])[>..] = ["y"];
    words[0] = out[..];
    let ws = if c { words[..] } else { other[..] };
    show(ws[0], clr(excl out));
}
```

(called `emit(excl buf, true)` with `buf` holding "abc"). With
`let ws = words[..]` it is rejected
(`tests/errors_tc/shrink_slice_variable_element_operand.honk`):
`honki/check/liveops.honk` `viewed_holder` gives up on a slice with a
second root. Fix: hold what every holder the slice may view holds; add the
case under `tests/errors_tc/`.
