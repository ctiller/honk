# honki roots a block's `return ... from` at its first call's argument only

`honki/check/extent.honk` (`from_param_root`) roots a block's
`return v from f` at the parameter of `f` that the block instance's first
`F(...)` gave it; `honki/check/funval.honk` (`block_instance`) reuses that
instance unjudged for later calls (as in
`docs/findings/honki-block-arguments-untraced.md`). With
`fn search<{F}>(xs: i64[:], ys: i64[:]) -> i64& { F(xs); F(ys); return xs[0]; }`,
`let s: i64& = search(a, b) { v => if v.len == 2 { return v[1] from search; } };`
then `b.clear();` while `s` is used (language §5.1 rule 3, §9.2 Return;
`docs/design/language/07.9-return-from.md`) is accepted and prints 2.

Fix: root the return at every argument the calls of the instance give it;
add a reject case.
