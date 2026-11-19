# honki misses a callee's store through a lent holder's reference field in three forms

Language §3.8 (a reference is followed) and §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`): `fn f(h: Holder&, x:
i64&) { h.node.p .= x; }` stores into the node `h.node` names, so after
`f(h, arr[0])` with `h = Holder { node: n }`, `n` holds a reference into
`arr`, and `arr.clear()` while `n` is used is an error
(`tests/errors_tc/store_bound_callee_record.honk`, which honki rejects).
`honki/check/nestcall.honk` (`ref_field_targets`) records that store only
when every view-holding field of the holder is such a reference and the
callee's own body writes through it, and records it on the local
holders those fields name, one reference hop below the parameter.
honki accepts each of these (`honki run` prints the value
read through `n`):

* `struct Holder { node: Node&, q: i64? }` (a direct view field beside
  the reference), `h = Holder { node: n, q: null }`, same `f`;
* `fn ff(h: Holder&, x: i64&) { f(h, x); }` called as `ff(h, arr[0])`
  (the store made by a callee of the callee);
* two reference hops, `struct Mid { node: Node& }`, `struct Holder {
  mid: Mid& }`, `fn f(h: Holder&, x: i64&) { h.mid.node.p .= x; }`, after
  which `arr.clear(); arr.push(5);` and the read through `n` prints `5`.

Fix: record which parameter paths a summary writes through a reference
(with the summaries' fixpoint for calls), and apply the store to what
that path names. Each form needs a reject case under `tests/`.
