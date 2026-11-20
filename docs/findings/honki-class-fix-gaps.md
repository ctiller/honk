# honki misses nested forms of the merged-root and aliased-parameter rules

Each accepted program below needs a reject case before a fix can land:

* `honki/check/roots.honk` (`merged_roots`) adds each branch's root of a
  conditional assigned to a view variable, but not those of a conditional
  inside a branch. With `related: u8[>..<]` outside the block and `y:
  u8[2]` inside it, `var s = y[..]; s = if c { y[..] } else { if k > 2 {
  related[..] } else { y[..] } }; related.clear(); print(f"{s}");` is
  accepted, while binding the same value with `var s = if c ...` is
  rejected at the clear ("cannot clear related while s ... may refer into
  related"), as §9.2 (merged values: "the union of candidate roots") and
  §5.2 (`docs/design/language/05.2-grow-shrink-arrays.md`) give both.
* `honki/check/growclass.honk` (`arg_roots`) reads no argument a nested
  function captures, so a call there counts as passing distinct storage:
  `fn f(x: i64[>..]&, y: i64[>..]&) { x.append(mk(y)); }` (`mk` pushing
  into its parameter) called as `fn outer(p: i64[>..]&, q: i64[>..]&) {
  fn inner() { f(p, q); } inner(); }` with `outer(a, a)` is accepted;
  §4.2 and §9.6 reject it as `f(a, a)` is
  (`tests/errors_tc/construct_grow_class.honk`).

Fix: recurse through nested conditionals in `merged_roots`; in
`arg_roots`, root a captured variable at what its capture names (a
captured parameter at the enclosing function's parameter, judged by that
function's calls).
