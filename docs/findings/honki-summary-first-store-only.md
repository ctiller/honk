# honki misses a callee's store through a reference field in three forms

`honki/check/nestcall.honk` (`thru_ref_store`) decides whether a callee's
store into reference parameter `h` goes through a reference field of it
from the first store the summary records for `h` (`Prog.sat`). With
`struct Holder { node: Node&, q: i64? }`:

```honk
fn f(h: Holder&, y: i64&, x: i64&) { h.q .= y; h.node.p .= x; }
```

called with a local `h` (inner block) whose `node` is an outer `n`, and an
inner `x`, stores a reference to `x` into `n`, which outlives it
(language §9.2 Store: the owner may be "caller storage behind a
parameter"). `honki check` accepts it and `honki run` prints `5` after
`x`'s block; with the two stores swapped it is rejected at `x` (3:50).

With `struct Holder { node: Node& }` and the same outer `n` and inner
`x`, `honki check` also accepts, and `honki run` prints `5` for each:

* three hops, `struct H2 { h: Holder& }`, `struct H3 { h2: H2& }`,
  `fn f(h3: H3&, x: i64&) { h3.h2.h.node.p .= x; }` given a local `h3`;
* through a local alias, `fn f(h: Holder&, x: i64&) { var r .= h.node;
  r.p .= x; }`.

Fix: record each summarized store's path (or whether any store into the
parameter goes through a reference field), not only the first, and add
each program above as a reject case.
