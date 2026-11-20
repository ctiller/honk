# honki misses what a block's parameter carries into a store or a return

Language §7.6 (`docs/design/language/07.6-static-function-values.md`): a
block runs where its call runs, its parameters bound to what the
function it is given to passes. honki accepts two reject cases built on
that:

* `tests/errors_tc/shrink_global_funval.honk`: nested `later()` calls
  `each_b(bs[..]) { n => G.s = n; }`, which stores views of `bs`'s
  elements into `G`; `bs.clear()` while `G` is used is accepted. The
  same two calls written in main are rejected at the clear (24:5).
* `tests/errors_tc/funval_return_loop_pass.honk`: `pick`'s block
  returns `s[0]`, `s` being what `apply(cur)` passes, `cur` set to `b`
  on the loop's second pass; `y.clear()` while `r = pick(x, y, G)` is
  used is accepted. So is `apply(b) { s => return s[0]; };` with no
  loop, and `apply(a) { s => return b[0]; };`: the block's return of a
  value rooted at `pick`'s parameter `b` is not mapped to `y`
  (§9.2 Return, `tests/lifetimes/funval_return_roots.honk`'s rule:
  such roots are the parameters', which callers map onto their
  arguments).

A block instance is checked at the first `F(...)` giving its argument
types and reused unjudged by later ones (`honki/check/funval.honk`
`block_instance`): with `fn h2<{F}>(a: const i64[:], b: const i64[:]) {
F(&a[0]); F(&b[0]); }`, `h2(G, loc) { x: const i64& => return x; };` in a
function returning `const i64&` (`G` a global, `loc` a local) is
accepted, `h2(loc, G)` rejected.

Fix: trace a nested body's block parameter to the arguments its
function passes (in the nested-body scan, `honki/check/storesum.honk`
`apply_nested`), and root a block's `return` at the home function's
parameters it names.
