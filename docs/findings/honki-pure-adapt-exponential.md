# honki re-walks flexible numeric operator trees exponentially

`docs/design/language/06.1-operators.md` types chains of numeric literals and flexible operators contextually across arbitrarily deep expressions.

In `honki/check/operators.honk`, `pure_adapt` (lines 195-199) recursively walks both operands of `Binary` nodes without memoization. `binary_context` invokes `pure_adapt` on `l` (and `r`) at every level (lines 317, 335, 338), and also re-checks `l` via `vcheck(g, a, src, l, t)` at line 351 whenever `lt != t`. On deep flexible numeric chains or binary trees, redundant recursive traversals across unmemoized nodes blow up checking time exponentially.

Fix: cache `pure_adapt` (and intermediate flexible contextual checks) per AST node index `e` in `honki/check/operators.honk`.
