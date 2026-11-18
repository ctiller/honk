# honki's copy roots miss an element read through a field and a part of a view argument's element

`honki/check/destroot.honk` (`value_roots`) gives a copy what each array a
slice may view holds only when the slice is a local named directly, and a
call result what a view argument's elements hold only when one type holds
the other. Language §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`)
rejects both programs below at `a.clear()`, as honk0 does; honki accepts
and runs them, printing the reused storage (`ZZZ`):

* `tests/errors_tc/store_source_read_back_slice.honk` with `let bs = hb.bs;
  var bx = bs[0];` replaced by `var bx = hb.bs[0];`.
* `tests/errors_tc/store_source_call_result.honk` with the slices' element
  `struct T { t: u8[:] }` (`HB { bs: T[:] }`, `arr = [T { t: a[..] }]`,
  `arr2 = [T { t: other[..] }]`) and `fn first(p: T[:]) -> Box { return
  Box { s: p[0].t }; }`, called as `bx = first(hb.bs);`: the result holds a
  part of an element though neither type holds the other.

Fix: resolve a slice read through a local holder's fields as for a local
slice, and let a result hold what an argument's elements hold whenever it
may hold a view of their type; add both under `tests/errors_tc/`.
