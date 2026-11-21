# honki misses a callee's store of a reference into an array whose elements hold references

`tests/errors_tc/shrink_merged_readback_store.honk` expects
`nodes.clear()` rejected at 33:5 (language §5.1 rule 4,
`docs/design/language/05.1-grow-only-arrays.md`; §3.10 for the view
`dst: Box[:]`): `put(boxes[..], nodes, true)` stores `r`, which may be
`h = &ns[1]`, a reference into `nodes`, in `boxes`. honki accepts it.

With `struct N { v: i64, next: N&? }` and `struct Box { n: N& }`, honki
also accepts `fn put(dst: Box[:], ns: N[>..]&) { dst[0] = Box { n: ns[1] };
}` called `put(boxes[..], nodes)`, and the reference form `fn put(dst:
Box[>..]&, ns: N[>..]&) { dst.push(Box { n: ns[1] }); }` called
`put(boxes, nodes)`, each followed by `nodes.clear()` while `boxes` is
used. With `struct N { v: i64 }` it rejects both ("cannot clear nodes
while boxes is still used"). `honki/check/storeargs.honk`
(`store_from_args`) records, for a reference parameter whose pointee
holds references, only what the argument's storage holds, never that
storage itself; the store summary (`honki/check/storesum.honk`) does not
say which.

Fix: record in the summary whether a store from a parameter may put a
reference into the storage it names (`&ns[1]`, `ns[1]` bound to a
reference field, a local bound so) or only what that storage holds
(`ns[1].next`), and root the holder at the argument's storage for the
first; the case's `r` may be either. A `put` storing only `ns[1].next`,
which points where `nodes` points, not into it, stays valid.
