# checkfree_parallel's message is a hint no spec text gives

`tests/errors_tc/checkfree_parallel.honk` rejects
`verified(abortfree) fn read(dist: i32[:], w: u32 in Pool.nodes) -> i32 { dist[w] }`
(an index type of another array, `docs/design/language/03.11-index-and-bound-types.md`)
with the message "so showing `dist.len >= Pool::nodes().len`". Neither
§3.11 nor `docs/design/04-proofs-and-lean-kernel.md` §4.1 words the
diagnostic. `honki check` reports "verified(abortfree) fn read keeps a
bounds check: nothing shows w < dist.len" at 14:78, the `[`
(`honki/check/abortfree.honk`, `judge_index`), which does not contain the
case's text. The case's column is
`docs/findings/cases-mid-token-positions.md`'s.

Fix: change the case's `message` to text naming the kept check, as the
other `tests/errors_tc/checkfree_*.honk` cases do ("verified(abortfree) fn
read keeps a bounds check"), along with that finding's column.
