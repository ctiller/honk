# honki never judges what move_from copies against its destination

`dst.move_from(src)` copies `src`'s elements over `dst`'s (language §3.3),
so where the elements hold views, each view is stored into the storage
`dst` views and must outlive it (§9.2 Store). `honki check` accepts both
of these:

* `tests/errors_tc/slice_move_escape.honk` (listed in
  `tests/baseline/honki.txt`): a generic `move<T>(dst: T[:], src: T[:])
  { dst.move_from(src); }` called as `move(saved[..], holders[..])`,
  `holders` viewing a local of a block `saved` outlives.
* The same copy made directly: `{ var local = [1, 2]; var holders =
  [local[..]]; saved[..].move_from(holders[..]); }` with `saved:
  i64[:][1]` outer; `honki run` then prints `saved[0].len` as `2` after
  `local`'s block.

Judging the call by the source slice's own root (`holders`) rejects valid
programs: with `holders: (const u8[:])[1] = ["abc"]`, with reference
elements all naming an outer `x`, or with `holders = [keep[..]]` and
`keep` outer, the copied views outlive `saved`. The store is of what the
source's elements hold (§9.5 read-back rule 3: caller precision applies
to what the elements view).

Fix: treat a `move_from` (direct, and in a callee's store summary, as
`honki/check/storesum.honk` records push and append) as storing the
roots the source's elements hold, judged against the outermost storage
the destination views; add ok cases for the three valid programs.
