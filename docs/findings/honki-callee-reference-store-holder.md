# honki misses a callee storing a reference to a caller's local into a holder

`tests/errors_tc/holder_copy_callee_store.honk` (listed in
`tests/baseline/honki.txt`): `fill(xs: N[>..]&, b: B&)` pushes
`N { v: 1.0, link: b }` into `xs`, and `make` returns a copy of `xs[0]`,
which links make's own `b`. Language §9.2 Return and §9.5 read-back rule 2
("tracks all stores into `C`") reject it; `honki check` accepts it.
`honki/check/storeargs.honk` (`store_from_args`) roots the caller's
holder at a reference argument only when it names an element or a whole
array (what a shrink frees), never at another local.

Rooting it there for every summary store mentioning the parameter is
too coarse: these valid programs (accepted by honki, printing 2.0) would
be rejected, since `xs` receives no reference to `b`:

* `fill(xs, refs, b) { refs.push(b); xs.push(N { v: b.v, link: null }); }`
* `fill` holding `let tmp = N { v: 0.0, link: b };`, or `var r: B? = null;
  r .= b;`, beside the same push.

Fix: record in the store summary, by declaration identity and
independently of the order bodies are checked, which parameter's
reference each store puts into which parameter (here `b` into `xs`
through a reference field), and root the holder at the argument only for
such stores; add the valid programs above as ok cases.
