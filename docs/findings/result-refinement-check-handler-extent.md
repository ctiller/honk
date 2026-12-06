# A local return refinement check misses its enclosing handler

`docs/design/04.8-evidence-scope.md` requires a runtime check where its
obligation arises; `docs/design/05.2-demands-through-honki.md` places a result
refinement at the return. The lexical handling rules are in
`docs/design/03.4-handler-scope.md`.

Consider `fn f(n: i64) -> (i64 where it > 0)` whose body installs a complete
inline `Check` handler, each member doing `return 1 from f`, and whose
handled region is `{ return n by runtime_check(); }`. Calling `f(0)` should
handle the failed refinement and return 1. The existing reference binary
accepted this invented program but exited 70 with an unhandled contract
failure at the return.

`honki/run/call.honk` invokes `result_refinement` only after evaluating the
whole body, after the inner handler has been removed. The new return-site
annotation preserves evidence identity but not the handler's extent.

Evaluate the local result-refinement obligation before leaving the return's
active handlers; add a handled failing-refinement case and a passing one.
