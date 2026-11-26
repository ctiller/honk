# honki misses what a block's parameter carries into a store

Language §7.6 (`docs/design/language/07.6-static-function-values.md`): a
block runs where its call runs, its parameters bound to what the
function it is given to passes.
`tests/errors_tc/shrink_global_funval.honk` is accepted: in nested
`later`, `each_b(bs[..]) { n => G.s = n; }` stores what `each_b` passes
into the captured `G`, so `bs.clear()` while `G` is used must be
rejected (27:5). Written in `main`, the same call is rejected at the
clear, through the block's store records (`honki/check/blockstore.honk`
`block_stores`: `Prog.bstore`, mapped by `Prog.bedge` to the call's
argument).

At `main`'s call of `later` (`honki/check/storesum.honk` `apply_nested`)
no such record exists: `each_b`'s instances are checked after `main` in
`Prog.fns` order (`bs_now` returns while `later`'s result is still
inferred; with `fn later() -> i64` the case is accepted too), so no block instance has
been checked; and `apply_nested` reads `later`'s text, where `n` names
nothing captured. Taking every argument of `each_b` as what `n` may view
would also reject valid programs whose function passes `F` only some of
its arguments. Candidate fixes (not picked): check those instances where
the nested function is called (as `bs_now` does for a block written in
the caller), or carry, between the checking rounds, a summary per
instance of which of its parameters each `F(...)` argument comes from.

Separately, a block instance is checked at the first `F(...)` giving
its argument types and reused unjudged by later ones
(`honki/check/funval.honk` `block_instance`): with `fn h2<{F}>(a: const
i64[:], b: const i64[:]) { F(&a[0]); F(&b[0]); }`, `h2(G, loc) { x:
const i64& => return x; };` in a function returning `const i64&` (`G` a
global, `loc` a local) is accepted, `h2(loc, G)` rejected.
