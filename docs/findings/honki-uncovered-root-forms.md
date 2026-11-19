# honki accepts two return and store forms this branch's fixes stop short of

Two fixes were kept to their cases' shapes; the same rules reject these
programs, which `honki check` accepts and no case pins:

* An inferred result's first return of one view of a local (language
  §7.1, §9.2 Return): `fn mk() { var a: i64[2] = [1, 2]; return a[0..1]; }`
  (`honki/check/infer.honk` `first_return` judges the root only of a
  multi-value call's results, `tests/errors_tc/inferred_result_forward_local.honk`).
* A callee's store through a local bound by reference to one parameter
  (§4.1, §9.2 Store): `fn f(a: Node&, x: i64&) { var r: Node& = a; r.p
  .= x; }` called as `f(a1, x)` with `x` in a block `a1` outlives
  (`honki/check/storesum.honk` treats a reference-typed local as an
  alias only when bound to a conditional,
  `tests/errors_tc/store_inexact_callee_merged.honk`; `let r .= a` is
  already judged).

Fix: drop the shape limits once a reject case for each form is added
under `tests/errors_tc/` (expected: "returning a reference rooted in a,
which dies with this function" at the return; "storing a reference
rooted at x, which does not outlive the destination" at `x`).
