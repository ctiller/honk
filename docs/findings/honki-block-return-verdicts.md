# Block-return verdicts no acceptance case pins

`honki/check/extent.honk` (`check_generic_from`, `from_param_root`) checks
a block's `return v from f`, `f` generic with a reference result, as a
returned value (§7.9, `docs/design/language/07.9-return-from.md`), and
roots it at `f`'s parameter that hands the block the parameter `v` is
rooted at. Verdicts this changes that no case pins (each needs a case):

* Not defined yet (was rejected as "expected a value of type i64&, got
  i64"): with `fn search<{F}>(xs: i64[:]) -> i64& { F(xs); return xs[0]; }`,
  `let s: i64& = search(a) { v => return b[0] from search; };` in main, `b`
  a local array: honki does not root `search`'s result at `b`. An ok case,
  and a reject case with `b.clear();` while `s` is used (§5.1), are needed.
* Rejected at the clear (was rejected at `F(xs)`, as above):
  `let s: i64& = search(a) { v => return v[3] from search; };` then
  `a.clear();` while `s` is used.
