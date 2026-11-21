# honki misses a callee pushing its reference parameter into an array of references

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Store; parameters inherit roots from each call site) and §3.8 (`&` in a
reference binding context is redundant). With `struct Node { v: i64,
left: Node? }`, `fn rest(c: (Node&)[>..]&, l: Node&) { c.push(l); }` and
`fn expr(c: (Node&)[>..]&) { var mine = Node { v: 7, left: null };
rest(c, mine); }`, `honki check` accepts, and `honki run` gets stuck
reading `ks[0].v` after `expr(ks)` in `main` (main's honki does the same,
also for `c.push(&l);`). `c[0] .= l;` in its place is rejected ("storing a
reference rooted at l ... rest is called with one rooted at mine").
`own_mask` in `honki/check/ownstore.honk` is called for push arguments
with `slot_ref` false, so a bare identifier pushed into an array whose
elements are references is not recorded; nearby forms are in
`docs/findings/honki-own-reference-store-forms.md`. Fix: pass `slot_ref`
from the pushed array's element type. The program needs a reject case
under `tests/errors_tc/`.
