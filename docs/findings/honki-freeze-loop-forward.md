# honki ends an excl lend's freeze at a loop back edge and at a forward

Language §9.6 (`docs/design/language/09.6-borrow-rights.md`): an `excl`
borrow's target is frozen until the borrow's last use. honki accepts:
1. `let r: excl i64[>..]& = excl w; for i in 0..2 { r.pop(); let n =
   w.len; print(f"{n}"); }`: the next iteration's pop still uses r. Also
   with `if c { excl z } else { excl w }`, and with `excl pp.y` of a
   reference parameter (`freeze_ref_paths`, `honki/check/frozen.honk`).
2. `let r2: excl i64[>..]& = excl r; let n = w.len; r2.pop();`, for a
   local `w` and for `pp.y`: the forwarded borrow does not keep the freeze.
`judge_freeze` (`honki/check/carried.honk`) bounds a freeze by positions
only, and `note_freeze` (`honki/check/lend.honk`) carries freezes for a
copy of the holder, not an `excl r` forward. Needs reject cases for each.
