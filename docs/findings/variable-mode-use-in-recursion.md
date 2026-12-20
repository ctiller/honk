# A local given to a `Sh..&` parameter, live across a recursive call

`docs/design/language/07.8-recursion.md` (§7.8) allows no non-fixed local
to be live at a call into the cycle.
`docs/design/language/08-adts-in-use.md` (§8.2): an unannotated local
"widens to `Shape..` when ... a `Shape..` consumer requires variable
mode". Neither says whether a local of fixed-size variants that such a use
widens is then non-fixed for §7.8.

```honk
fn vsr(s: Sh..&) -> i64 { ... }
fn mk(k: i64) -> Sh { ... }
fn d(s: Sh..&, k: i64) -> i64 {
    if k == 0 { return vsr(s); }
    let t = Sh.Line { n: k };               // 1; or 2: let t = mk(k);
    return d(s, k - 1) + vsr(t);
}
```

honki rejects 1 ("d calls into its recursive cycle while non-fixed-size
local t ... is in scope") and accepts 2. honkc accepts both: `t`'s
storage has a fixed size in each.

Question: is `t` a non-fixed local of §7.8 in 1, in 2, in both or in
neither?
