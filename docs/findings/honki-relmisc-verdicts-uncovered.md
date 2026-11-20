# honki verdicts on links and blocks that no case pins

Each program needs an acceptance case under `tests/`.

Rejected:
1. A block given to a function in its recursive cycle whose value is an
   `if` or `match` of interpolated literals: at the block's call, "calls
   into its recursive cycle". §3.7 (a fresh `u8[>..]`) and §7.8
   (`docs/design/language/07.8-recursion.md`).
2. `fn find(p: N&, xs: N[>..]&) -> i64 { return xs.index_of(p); }` called
   as `find(if c { os[0] } else { ns[1] }, ns)`: "it was read out of p,
   which a call gives views a conditional chose from two storages".
   §9.5 rules 2/3 and §3.3 (`index_of` needs an exact root). The message
   wrongly calls `p` something read out of; `p` is the reference itself.
3. `fn keep(h: H[>..]&, a: N&, b: N&) { var r .= a; r .= b; ... }`
   called as `{ var y = N { v: 42 }; keep(hs, x, y); }`, `x` outside the
   block: at keep's `.=`, "re-binding r with a reference rooted at a
   different scope depth". §9.2 rebinding (same depth only).
