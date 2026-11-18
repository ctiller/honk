# honki misses pool values escaping their with

`docs/design/03.7-capability-instances.md` (Region scoping and identity):
a value whose type names a capability's pool cannot outlive the `with`
that handles it. `honki/check/poolregion.honk` checks only the `with`'s
own value, and `pool_named` stops at depth 12, so `honki` accepts:

* a `with` whose value is `S12<Pool>`, where `struct S0<G: Pool> { i: u32
  in G.nodes }` and each `Sk<G: Pool> { s: Sk-1<G> }`; indexing
  `Pool::nodes()` under a later `with Arena(b)` with the escaped
  `e.s...s.i` (2, from a 3-element pool) then fails at run time with
  `index 2 out of bounds (length 1)`, though an index type needs no
  bounds check (`docs/design/language/03.11-index-and-bound-types.md`);
* `fn make(a: append i32[>..]&) -> u32 in Pool.nodes { with Arena(a) {
  return 0 as (u32 in Pool.nodes); } }`, which runs and prints `0`.

Depth 11 is rejected. Fix: walk types without a depth bound (a visited
set), and judge every way out of the region (`return`, `break`, stores
to outer places), not only its value.
