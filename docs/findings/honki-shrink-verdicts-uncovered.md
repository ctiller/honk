# Spec-settled shrink verdicts no acceptance case pins

The contract (`docs/rules/testing.md`) is the cases under `tests/`. The
verdicts below are settled by the cited text and are honki's, but no
case pins them, so an implementation may get them wrong unseen. Each
names the case it needs.

1. `capability Pools { fn nodes() -> append i64[>..]&; fn edges() ->
   append i64[>..]&; fn reset() X; }`, handler `Arena(var nodes, var
   edges)`, in its `with`: `let r .= Pools::P()[0]; Pools::reset();
   print(f"{r}");`: a reject case at the reset call for (X, reset's body, P):
   (`excl`, empty, nodes), (`excl(nodes)`, empty, nodes), (`excl`,
   `edges.clear();`, nodes), (`excl(edges)`, empty, edges); honki
   rejects each there.
   `docs/design/03.7-capability-instances.md`: "A call of an `excl` member
   is an excl use ... of all of the handler's own storage, and of an
   `excl(p)` member of the arrays the members it names return".
2. Nested `fn g(n: i64) { G.clear(); }` and `fn f(s: i64[:], n: i64) {
   print(f"{s}"); g(n); }`, call `f(G[..], 1)` (or the parameters
   swapped): a reject case at the call (honki rejects there). §5.1,
   captured locals:
   "(transitively) shrinks", and rules 1 to 4 apply at the call.
