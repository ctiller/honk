# honki misses a pool's growth under construction through a `var` reference or a `let` of a `let`

Language §4.2 (`docs/design/language/04.2-construction-contexts.md`):
"During in-place element construction within an array, nothing may grow
that array ... Operations that cannot be proven to target distinct arrays
are rejected"; §4.3 builds an element holding `in pool` references in the
pool. With `N<G>`, `Graph` and `grow<G: Graph>()` as in
`tests/errors_tc/construct_grow_push_inpool.honk`, `honki check` accepts

```honk
var P .= Graph::nodes();
P.push(N<Graph> { link: null, key: grow<Graph>() });
```

and `let P .= Graph::nodes(); let Q .= P; Q.push(N<Graph> { link: null,
key: grow<Graph>() });`, while it rejects the same push through `let P .=
Graph::nodes();` at `grow`, and through `let Q .= P;` when `P` is a local
array. `honki/check/growth.honk` (`var_owner`) gives a reference local the
pool's identity only when it is a `let` whose initializer is the member's
call (`rinit`, `honki/check/stmt.honk`). Fix: follow a reference local to
the pool through `let` chains, and treat a `var` reference that may name
the pool as the pool; add both as cases under `tests/errors_tc/`.
