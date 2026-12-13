# `honki` `use` witness checking misses destination/callee `exists` scopes and over-collects statement operands

`honki/check/quants.honk` (`collect_expr_exists`, `check_expr_by`, `check_stmt_by`) disagrees with `docs/design/04.8-evidence-scope.md` and `docs/design/04-proofs-and-lean-kernel.md` §4.1 on which `exists` binders an evidence `by` block's `use e;` statements cover:

* **Destination refinements and `resume` omitted**: `e by { use w; }` rejects `use w;` with `use has no matching exists binder` when converting `e` to a refined `let`/`var` binding, assignment target, call argument, or `return`/tail result whose `where` predicate has `exists` (`let x: (i64 where exists k: i64, it == k + k) = 6 by { use 3; };`), and at `resume 6 by { use 3; };` for an `effect` member with `ensures exists k: i64, result == k + k;`.
* **Callee forms omitted or mis-scoped**: `collect_expr_exists` skips capability-member calls (`R_CAP`, `Cap::op(5) by { use 5; }`) and method-call receiver expressions (`get_s().val() by { use 1; }` where `c.callee` is `Dot`), and on generic calls (`need<i64>(5) by { use 5; }` for `fn need<T>(x: T) requires exists y: T, y == x;`) resolves the uninstantiated binder type `T` in the caller's scope (`unknown type: T`).
* **Statement evidence over-collects operand expressions**: `check_stmt_by` calls `collect_expr_exists` on `Assign` and `IncDec` operands, accepting `a[idx()] += 1; by { use 0; }` when `idx()` has `requires exists k: i64, k == 0;` even though §4.8 excludes expression-computation obligations from statement evidence.

Fix: collect `exists` binders from the exact obligations covered under `docs/design/04.8-evidence-scope.md`, instantiated at the call's type arguments.
