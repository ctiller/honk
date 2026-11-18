# honki joins different-length array literal branches only of literal elements

`docs/design/language/06.4-control-expressions.md` §6.4 rule 5 joins array
branches of different lengths at `T[]`. `honki/check/litjoin.honk`'s
`lit_leaves` counts a branch as a literal only when every element is
itself a literal, so `honki` rejects, with "branches have mismatched types":

* `let p: i64 = args.len; let x = if c { [p, p] } else { [p] };`
  (`i64[2]` vs `i64[1]`);
* `let x = if c { [[1, 2], [3, 4]] } else { [[5, 6]] };`
  (`i64[2][2]` vs `i64[2][1]`).

`honkc run` prints `2 [1, 1]` and `2 [[1, 2], [3, 4]]` for them (with `c`
true). Fix: join any array literal branch as rule 5 says, with the fix of
`docs/findings/honki-stored-array-branch-join.md` for stored `T[k]`.
