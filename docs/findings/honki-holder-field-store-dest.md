# honki judges a callee's push through a holder's reference field against the holder

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Store: a store reached through a reference lands in what it names;
parameters inherit roots from each call site) and §7.8 (cycle store
rule). With `struct Node { v: i64, left: Node? }`,
`struct K { r: Node? }`, `struct Ctx { nodes: append K[>..]& }` and
`fn h(x: Ctx&, l: Node&) { x.nodes.push(K { r: l }); }`, `honki check`
accepts, both without and with the own-store rule of
`honki/check/ownstore.honk`:

* `fn expr(c: K[>..]&) { var mine = Node { v: 7, left: null }; var x = Ctx { nodes: c }; h(x, mine); }`,
  with `main` reading `ks[0].r` back after `expr(ks)`: `honki run` gets
  stuck;
* in a recursive cycle,
  `fn f(c: K[>..]&, l: Node&, n: i64) -> i64 { var x = Ctx { nodes: c }; h(x, l); return g(c, n); }`
  with `g` calling `f(c, mine, k - 1)` for a local `mine`.

`honki/check/storesum.honk` (`outlives_store`) takes the local `x` as
the destination, not the `c` its field names: `thru_ref_store`
(`honki/check/nestcall.honk`) recognizes a store through a reference
field only in an assignment, not a push. In the cycle, `f`'s summary
does not carry `h`'s store of `l` (as for `hop` in the own-store
finding), and `honki/check/cyclestore.honk` sees no store in `f`.

Options: treat a push through a reference field read below a parameter
as `thru_ref_store` treats an assignment; carry a callee's store
through a holder argument into the caller's summary; or make such a
call "does not define this yet". Each program needs a reject case under
`tests/errors_tc/`.
