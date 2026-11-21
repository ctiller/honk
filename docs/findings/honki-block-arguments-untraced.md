# honki misses what a block's parameter carries into a store or a return

Language §7.6 (`docs/design/language/07.6-static-function-values.md`): a
block runs where its call runs, its parameters bound to what the
function it is given to passes. honki accepts two reject cases built on
that:

* `tests/errors_tc/shrink_global_funval.honk`: a nested function's body
  is judged at its call by its text (`honki/check/storesum.honk`
  `apply_nested`), where the block parameter `n` of `each_b(bs[..]) { n
  => G.s = n; }` names nothing captured, so `bs.clear()` while `G` is
  used is accepted, with that one call in `later` too. Written in
  `main`, it is rejected at the clear (24:5).
* `tests/errors_tc/funval_return_loop_pass.honk`: a block's `return`
  gives its home `pick` an untraced summary term (`honki/check/retterms.honk`
  `note_return`), and a call with one is rooted at its deepest argument
  alone, the first of equal depths (`retroots.honk` `call_roots`):
  `r = pick(y, x, G)` is rejected at `y.clear()`, `pick(x, y, G)` not.
  So is `apply(b) { s => return s[0]; };` with no loop accepted. A
  returned local assigned from two parameters, as `cur` is, is untraced
  too (`docs/findings/honki-untraced-result-first-argument.md`).

A block instance is checked at the first `F(...)` giving its argument
types and reused unjudged by later ones (`honki/check/funval.honk`
`block_instance`): with `fn h2<{F}>(a: const i64[:], b: const i64[:]) {
F(&a[0]); F(&b[0]); }`, `h2(G, loc) { x: const i64& => return x; };` in a
function returning `const i64&` (`G` a global, `loc` a local) is
accepted, `h2(loc, G)` rejected.

Fix: trace a block parameter in `apply_nested` to what its function
passes; root a block's `return` at the home's parameters it names, and
keep every root an untraced call result may have.
