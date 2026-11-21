# honki copies a join of arrays of different kinds instead of viewing it

`docs/design/language/06.4-control-expressions.md` §6.4 rule 7: arrays
and slices of one element type join as a slice where a branch is a
slice or usage requires one, and "Joined arrays become whole-array views
(§3.10), writable only if all branches permit element writes (§9.5)".

`tests/typing/branch_slice_joins.honk` (listed in
`tests/baseline/honki.txt`) fails. `honki check` stops at 47:23, "cannot
assign through this path (const, or a read-only instantiation, §9.5)",
in `fn bump(xs: i64[:]) { xs[0] += 1; }`, reached by line 124's
`bump(if c { nums } else { more })` with `var nums: i64[3]` and `var
more: i64[>..]`: both branches are writable. With that call written
`bump(nums)`, it stops at 129:47 alike (`with_pick`'s `F(if c { a } else
{ b })`, `a: i64[2]&`, `b: i64[>..]&`). With that one also rewritten,
`honki run` prints `anna gold 12` and `1 XBCD Xbc Xef` where the case
expects `Anna` (`let view = if c { nm } else { "nobody" };`, `var nm:
u8[..16]`, then `nm[0] = 'A'`) and `100` (`var w: i64[:] = if c { nums }
else { more }; w[0] = 100;`): the selected array was copied.

In a program of its own, fixed arrays of two lengths (`i64[2]`,
`i64[3]`) joined at `i64[:]` are viewed (a write through the join shows
in the array), and so is a `u8[>..]` beside a string literal; a fixed or
limited array beside a grow-only array or a literal is not.
`honki/check/kwblock.honk` (`join`, `slice_join`, `branch_join`) decides
the join's type; `honki/check/floats.honk` (`conv_branch`) converts each
branch. `docs/findings/honki-match-slice-join-verdicts-uncovered.md`
covers a `match`'s arms only.

Fix: join such branches as the whole-array view of the selected array,
writable where every branch permits element writes and `const T[:]`
otherwise, in the checker and in the run.
