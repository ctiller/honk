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
