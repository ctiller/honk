# honki misses some implicit copies of a conditional's non-fixed value

`docs/design/language/04.1-values-and-passing.md#4.1`: at an operand, or
the value a `for` works on, an `if` copies the branch taken, and a
non-linear non-fixed value needs `copy()`. With `a, b: i64[>..]`, honki
accepts:

* `(if c { a } else { b }) == a` and `(if c { a } else { b })[0]`
  (operands), though `.len` on the same value is rejected;
* `for &e in (if c { a } else { b }) { .. }` (only `for e in` is judged;
  §4.1 does not distinguish the binder form);
* `fn two(p: i64[>..]&, q: i64[>..]&) -> i64[>..], i64[>..] { return p, q; }`
  (multi-value return of storage the function does not own, while
  `return p;` alone is rejected).

Fix: route these through `branch_copy` / `ret_copy` as the `.len`, `match`,
by-value `for` and single `return` paths in `honki/check/` are.
