# The reference checker mishandles joined slice writability

`docs/design/language/06.4-control-expressions.md` joins arrays as views,
writable only when every branch permits element writes (§9.5). Joining
must not copy the selected array at a slice destination.

`tests/typing/slice_join_writable_arrays_ok.honk` writes through both an
if and a match join, selecting both arrays, and must print `11 22 13 24`.
The reference interpreter prints `11 2 13 4`: the match writes do not reach
the selected arrays.
`tests/errors_tc/slice_join_match_readonly_branch_reject.honk` instead
joins a writable slice with a const global array; the reference checker
accepts its write. The if-shaped neighbor pins the same restriction.

Preserve each branch's rights and view identity through joining in
`honki/check/kwblock.honk` and `honki/check/constness.honk`, taking the
read-only restriction whenever any branch has it.
