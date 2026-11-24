# honki misses own-element stores in generic callees and slice-to-inner-block calls

Language §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`), §7.7,
and §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`).

With `struct N { v: i64, next: N&? }`, `struct Box { n: N& }`, and outer
`boxes: Box[>..]`, `honki/check/ownstore.honk` (`own_elem_param`) still
wrongly accepts:

* a generic `put<T>(dst: Box[:], ns: T[>..]&)` doing `dst[0] = Box { n: ns[1] };`
  (or one generic over another parameter), because `own_elem_param` does not
  read generic types;
* the slice form `put(boxes[..], inner)` where `inner: N[>..]` is declared
  inside a block nested within `boxes`'s scope.

See also `docs/findings/honki-own-reference-store-forms.md` for `put2`
forwarding its parameters to `put`.

Fix: support generic parameter types in `own_elem_param` and check slice-rooted
destinations against inner-block own-element stores, with reject cases under
`tests/errors_tc/`.
