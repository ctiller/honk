# honki misses a callee's store into the elements a slice parameter views

A by-value slice parameter views its caller's array (language §3.10,
`docs/design/language/03.10-slices.md`), so `fn put(dst: Box[:], ns:
N[>..]&) { dst[0] = Box { n: ns[1] }; }` called as `put(boxes[..],
nodes)` stores a reference into `nodes`'s elements in `boxes`; §5.1
rule 4 then rejects `nodes.clear()` while `boxes` is used.
`tests/errors_tc/shrink_merged_readback_store.honk` (the stored `r`
being `h = &ns[1]` or `h.next`) expects that (33:5). honki accepts it,
and accepts the direct store above too: the call records no store into
`boxes`.

`honki/check/storesum.honk` (`apply_summary`) maps a summary's store
into a by-value parameter only for a writable view holding views
(`wslice` and `holds_view`); whether `dst: Box[:]`'s case is missed
there or in the summary's masks is not settled here. Fix: record a
store into a slice parameter's elements on the array its argument
views, as a reference parameter's is.
