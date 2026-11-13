# checkfree and the `q[qh]` check

Language §10.5: checkfree is judged on exactly the listed discharges, which
leave the check on `q[qh]` under `while qh < q.len` with no `0 <= qh` guard,
so `tests/optimizer/checkfree_bfs.honk` (ok) is contradicted (open question
F18).
