# honki misses a view in a field of a holder's element as an operand

`docs/design/language/05.1-grow-only-arrays.md` rule 1 rejects
`show(hs[0].s, clr(excl out))` below, as honk0 does ("hs[0].s, evaluated
earlier in the statement, may still refer into out"). `honki run` accepts
it and prints `ZZZ 0` from the cleared storage; `ws[0].s` with
`let ws = hs[..]` is accepted alike:

```honk
struct H { s: const u8[:] }
fn clr(out: excl u8[>..]&) -> i64 { out.clear(); out.append("ZZZZ"); return 0; }
fn show(w: const u8[:], n: i64) { print(f"{w} {n}"); }
fn emit(out: excl u8[>..]&) {
    var hs: H[>..] = [H { s: "x" }];
    hs[0].s = out[..];
    show(hs[0].s, clr(excl out));
}
```

(called `emit(excl buf)` with `buf` holding "abc"). `show(words[0], ...)`
for `words: (const u8[:])[>..]` is rejected.
`honki/check/liveops.honk` `live_operand` asks `held_kind` with `fields`
false for a slice operand, and `held_kind` stops at a field there. Fix:
follow a field of an element of a holder as an element is followed; add
both forms under `tests/errors_tc/`.
