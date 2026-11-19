# Spec-settled pool-construction and reference-result verdicts no case pins

honki gives these verdicts (main gave the opposite); no case under
`tests/` pins them. Each needs the case named.

With `struct N<G: Graph> { link: N<G>&<u32 in G.nodes>?, key: i64 }`,
`capability Graph { fn nodes() -> append N<Graph>[>..]&; }` handled by
`Arena(var nodes: N<Graph>[>..])`, and `grow<G: Graph>() -> i64` (or a
non-generic `grow2() / { Graph }`) pushing into the pool, a reject case at
the call for each of `Graph::nodes().push(N<Graph> { link: null, key:
grow<Graph>() })`, the same with `grow2()` or with `key: {
Graph::nodes().push(..); 1 }`, and `Graph::nodes().push(g())` where `g`
pushes and returns an `N<G>`. §4.3
(`docs/design/language/04.3-in-place-construction.md`) builds a fresh
fixed-size aggregate holding relative references in its receiving
storage; §4.2 lets nothing grow the array meanwhile.

Through `let P .= Pools::first();` (`append u8[][>..]&`): a reject case
at the call for `P.push(extra<Pools>())` with `extra` pushing into
`G::first()`, and for `Pools::first().push(extra(P))` with `extra(q:
u8[][>..]&)` pushing into `q` (§4.2: P names the pool's array, §3.8).

With `struct Ring { next: Ring&<u32>, v: i64 }`, `struct Two { a:
Ring[2] }`: an ok case reading `two(ts).a[1].next.v` and
`arr(ts)[1].next.v` for `two(ts: Two[>..]&) -> Two&` and `arr(ts:
Two[>..]&) -> Ring[2]&` (§3.9 forbids reading links only out of a copy,
a popped element or a construct's value; a reference result names
storage, §3.8).
