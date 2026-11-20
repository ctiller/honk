# No case covers a write through a reference held in a by-value argument

honkc's prover treated a call whose only way to write is a reference
stored inside a by-value argument as changing nothing, and so proved a
later `requires` the call had falsified:

```honk
struct List { first: i64, n: i64 }
struct LR { l: List& }
fn at2(l: List, i: i64) -> i64 requires 0 <= i && i < l.n; { return l.first + i; }
fn zl(s: LR) { s.l.n = 0; }
fn v(x: i64) -> i64 {
    var d = List { first: 0, n: x };
    if 0 < d.n { let s = LR { l: d }; zl(s); return at2(d, 0); }
    return 0;
}
```

`docs/design/04-proofs-and-lean-kernel.md` §4.1: a call's `requires` is an
obligation at the call; `zl` writes `d.n` through `s.l` (language §3.8,
§7.2), so `0 < d.n` no longer holds at `at2`. honkc now forgets every
field, length and `var` value such a call could reach. honk0 erases
proofs and never checks this; honki's verdict was not measured.

Needed: a reject case of this shape (proof phase, at the `at2` call), with
an ok counterpart where the stored reference names another variable.
