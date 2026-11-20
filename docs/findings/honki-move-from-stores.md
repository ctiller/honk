# honki never judges a direct move_from against its destination

`dst.move_from(src)` copies `src`'s elements over `dst`'s (language §3.3),
so where the elements hold views, each view is stored into the storage
`dst` views and must outlive it (§9.2 Store). A callee's `move_from`
between its parameters is judged at its calls
(`honki/check/movestore.honk`, pinned by
`tests/errors_tc/slice_move_escape.honk`), but the same copy made
directly is not: `honki check` accepts `{ var local = [1, 2]; var
holders = [local[..]]; saved[..].move_from(holders[..]); }` with `saved:
i64[:][1]` outer (`honki/check/movefrom.honk` checks types only), which
needs a reject case.

These valid programs are accepted (each `move<T>(dst: T[:], src: T[:])
{ dst.move_from(src); }` called as `move(saved[..], holders[..])` in a
block `saved` outlives), and need ok cases, since judging the call by the
source slice's own root (`holders`) would reject them: `holders:
(const u8[:])[1] = ["abc"]`; reference elements all naming an outer `x`;
`holders = [keep[..]]` with `keep` outer.

Fix: judge a direct `move_from` as the call does, by the roots the
source's elements hold against the outermost storage the destination
views.
