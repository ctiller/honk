# `arr_elem_holds` treats limited arrays (`A_LIMITED`) as resizable

`honki/check/wholeassign.honk` (`arr_elem_holds`, line 440) checks `if u.k == TK.Arr` without excluding fixed-storage limited arrays (`u.b == A_LIMITED`, §5.3, §9.6). Because a limited array may appear as a non-tail sibling field alongside a resizable tail array of a different element type, `honki/check/nestsum.honk` (`nested_shrink`, lines 555-556) and `honki/check/carried.honk` (`loop_carried`, lines 229, 236) — which pass the owner struct type `S` to `arr_elem_holds` — falsely reject shrinks of the non-matching tail:

- `struct S { n: i64, a: i64[..4], v: u8[>..] }` with `q` merged across `&m` and `&s.n`:
  - Direct `s.v.clear()` is accepted by `honki` (`whole_borrows` passes `u8[>..]`).
  - `fn wipe() { s.v.clear(); } wipe(); print(f"{q}");` and `while i < 2 { s.v.clear(); if i == 0 { q .= &s.n; } print(f"{q}"); i += 1; }` are rejected by `honki` because `arr_elem_holds(g, S, i64, 0)` matches `a: i64[..4]`.

Fix: guard `arr_elem_holds` in `honki/check/wholeassign.honk` with `u.b != A_LIMITED` (since a struct can have at most one non-limited resizable array, in its tail field), and/or use `g.nty[sh.recv]` when `sh.recv >= 0` in `honki/check/carried.honk`.
