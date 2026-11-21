# The reference interpreter loses writes through a joined match slice

`docs/design/language/06.4-control-expressions.md` joins arrays as views,
writable only when every branch permits element writes (§9.5). Joining
must not copy the selected array at a slice destination.

`tests/typing/slice_join_writable_arrays_ok.honk` writes through both an
if and a match join, selecting both arrays, and must print `11 22 13 24`.
The reference interpreter prints `11 2 13 4`: the match writes do not reach
the selected arrays.

Preserve each branch's view identity through a match join (see
`honki/check/kwblock.honk`).
