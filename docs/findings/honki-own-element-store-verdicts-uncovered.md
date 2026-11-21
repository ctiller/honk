# Own-element store verdicts honki gives that no case pins

Store summaries now count as a reference parameter stored itself
(`own_mask`, `honki/check/ownstore.honk`) an element of the array it
names given for a reference slot (`&ns[1]`, `Box { n: ns[1] }`), each
branch of an `if`/`match` there, and a local bound once by reference
(`let h = &ns[1];`, `.=`, a reference-typed `let`) to such a value
(`honki/check/ownlocal.honk`); a call roots the holder given at that
argument's storage (`honki/check/storeargs.honk`). Language §4.1, §9.2
and §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`)
settle each verdict below; only
`tests/errors_tc/shrink_merged_readback_store.honk` pins one.

With `struct N { v: i64, next: N&? }`, `struct Box { n: N& }` and main's
`nodes: N[>..]`, `boxes: Box[>..]`, honki rejects `nodes.clear()` while
`boxes` is used after `put(boxes[..], nodes)` (main's honki accepts) for
`put(dst: Box[:], ns: N[>..]&)` doing `dst[0] = Box { n: ns[1] };`,
`let h = &ns[1];` or `let h .= ns[1];` then `dst[0] = Box { n: h };`
(also in a `for` body, or called in a `for` loop, or recursive),
`var h = &ns[0]; h .= ns[1];` then the same, and `Box { n: if c { ns[1] }
else { ns[0] } }`; and `dst.push(Box { n: ns[1] })` with `dst:
Box[>..]&` called `put(boxes, nodes)`, also rejected at the store when
the array given is declared in a block inside `boxes`'s scope.
Each needs a reject case under `tests/errors_tc/`.

Stay accepted, each needing an ok case: `put` storing `ns[1].next`
(directly or through `let h = &ns[1]; let nx = h.next;`), and `var h:
N& = o; h = ns[1];` (a write through `h`) then `Box { n: h }`. Still
accepted, wrongly (§5.1, §7.7): a generic `put<T>(dst: Box[:], ns:
T[>..]&)` doing `dst[0] = Box { n: ns[1] };`, or one generic over
another parameter (own_elem_param reads no generic type); the slice form
`put(boxes[..], inner)` with `inner` declared in that inner block, and
a `put2` passing its
parameters on to `put` (`docs/findings/honki-own-reference-store-forms.md`).
