# Conditional excl lends of a reference parameter's field: verdicts no case pins

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): while an
`excl` borrow is live its target is frozen, "Its ancestors ... are frozen
with it; disjoint siblings ... are not"; §9.2 Merged values: a
conditional's value may be either branch's. honki
(`honki/check/frozen.honk`, `freeze_ref_paths`) now freezes `pp.y` for
`let r: excl i64[>..]& = if c { excl z } else { excl pp.y };` in `fn
f(pp: excl P&, c: bool)`, `struct P { x: i64[>..]&, y: excl i64[>..]& }`
(`tests/errors_tc/shrink_readback_param_merged.honk`). Cases needed:

1. Reject, newly (honki accepted them): `let n = pp.y.len;` before
   `r.pop();` ("cannot use pp.y: it is lent exclusively to r"), and `let n
   = g(pp);` there, `g(q: P&)` ("cannot use pp", the ancestor), and
   `use2(excl r, pp.y);` for `use2(r: excl i64[>..]&, s: i64[>..]&)`.
2. Accept, as before: `let s = pp.x[..];` before `r.pop();` (a disjoint
   sibling), `use2(excl r, pp.x);`, and `let s = pp.y[..];` after `r`'s
   last use.

The unconditional `let r: excl i64[>..]& = excl pp.y;` followed by the
same `let s = pp.y[..]; r.pop(); print(f"{s}");` is left as it was: honki
rejects it at the pop ("cannot pop pp while s is still used"), not at
the use of `pp.y`.
