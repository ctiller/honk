# honki misses stores of a reference to a local through some call forms

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Store; parameters inherit roots from each call site). With
`struct Node { v: i64, left: Node? }`, `struct K { r: Node? }`,
`fn rest(c: K[>..]&, l: Node&) { c.push(K { r: l }); }` and, in
`fn expr(c: K[>..]&, o: Node&)`, `var mine = Node { v: 7, left: o };`,
`honki check` rejects `rest(c, mine);` (the store summary records `l`
itself stored, `honki/check/ownstore.honk` `own_mask`), but accepts:

* `fn inner() { rest(c, mine); } inner();` (a nested function's call);
* `twice() { i => rest(c, mine); };` with `fn twice<{F}>() { F(0); F(1); }`;
* `hop(c, mine);` with `fn hop(c: K[>..]&, l: Node&) { rest(c, l); }`,
  top-level or nested in `expr` as `fn hop(l: Node&) { rest(c, l); }`
  (the summary's own-store bits are not carried through a callee's
  call); `honki run` of either gets stuck reading it back;
* `rest` written `var w = K { r: l }; c.push(w);` (a local made from `l`);
* `c.push(K { r: mine });` written in `expr` itself: `root()` in
  `honki/check/roots.honk` roots a literal's reference field given a
  place whose type holds a reference at what that place holds, not the
  place (as `docs/findings/honki-optional-result-roots.md` finds for a
  return).

Each keeps a reference to `mine` in the caller's array past `expr`, and
each needs a reject case under `tests/errors_tc/`.

Fix: record a reference parameter stored whole through a local of the
callee, through its calls, and through nested and block calls, and root
such a literal field at the place.
