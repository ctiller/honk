# honki judges some narrowed optional arguments of a storing callee wrongly

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Store; Rebinding and loops) and §3.8 (a narrowed optional is a
transparent `T&`). With `struct K { r: Node? }`,
`fn rest(c: K[>..]&, l: Node&) { c.push(K { r: l }); }` and, in
`fn expr(c: K[>..]&, o: Node&)`, `honki check`:

* with `struct Node { v: i64 }`, rejects `var rr: Node? = null; rr .= o;
  if rr { rest(c, rr); }` and `let rr: Node? = o; if rr { rest(c, rr); }`
  ("storing a reference rooted at l ... rest is called with one rooted
  at rr"), though `rr` names `o`: `honki/check/storesum.honk`
  (`outlives_store`) roots an argument whose pointee holds no reference
  at its own slot;
* with `struct Node { v: i64, left: Node? }` and
  `var mine = Node { v: 7, left: null };`, accepts
  `var rr: Node? = o; for i in 0..2 { if rr { rest(c, rr); } rr .= mine; }`,
  whose second iteration stores a reference to `mine` into the caller's
  array: the loop's call is not judged again under the rebinding.

The first needs an ok case under `tests/lifetimes/`, the second a
reject case under `tests/errors_tc/`.
