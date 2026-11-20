# Cycle store verdicts no acceptance case pins

`honki/check/cyclestore.honk` judges these programs as the §7.8 cycle
store rule and forwarded parameters
(`docs/design/language/07.8-recursion.md`) say, but no case under
`tests/` covers them. With `struct Cell { v: i64, link: Cell&? }`,
`fn apply<{F}>(n: i64) -> i64 { return F(n); }` and main calling
`f(a, b, 2)` on two locals:

* `fn f(p: Cell&, q: Cell&, n: i64) -> i64 { q.link .= p; return
  apply(n) { k => if k > 0 { f(p, q, k - 1) } else { 0 } }; }` is
  accepted: the block passes `p` on (forwarded). Needs an ok case.
* `fn f(p: Cell&, q: Cell&, n: i64) -> i64 { fn g(k: i64) -> i64 {
  q.link .= p; if k > 0 { var local = Cell { v: 5, link: null }; return
  f(local, q, k - 1); } return 0; } return g(n); }` is rejected at `p`
  ("references may only be passed down, not stored, inside a recursive
  cycle"). Needs a reject case.
* In `tests/errors_tc/cycle_read_through_target.honk`, `rest` storing
  `c.nodes.push(...)`, or a local bound to it, into `left_node.right` is
  rejected there as that case's `r` is: a push's result is rooted where
  its array is (§3.3) and `left_node` is not passed on. Needs reject
  cases.
* `tests/errors_tc/cycle_read_through_global.honk` with main also
  declaring `var outer: Node..[>..] = [];` and `var c0 = Ctx { depth: 0,
  nodes: outer };` beside `keep`, and calling `expr(c0)` where it calls
  `expr(c)`, is accepted: `expr`'s parameter `c` is not main's inner `c`
  (§7.5), and the node kept lies in `outer`, declared in `keep`'s block
  (§9.2 Store). Needs an ok case.
