# honki's `if` misses two array joins of language §6.4

`docs/design/language/06.4-control-expressions.md` §6.4 rule 7 joins a
slice branch with an array branch as a slice, the array viewed; rule 5
widens fixed-array branches of different lengths to an owned array. With
`s: const i64[:]`, `w: i64[2]`, `arrf() -> i64[2]`, `arr3() -> i64[3]`:

* `let x: i64[>..] = if c { s } else { w };` (or `{ arrf() } else { s }`)
  passes `honki`'s checker and is stuck at run time on either branch;
* `let x: i64[>..] = if c { w } else { arr3() };` (or `{ arrf() } else
  { [1, 2, 3, 4] }`, "i64[2] vs i64[4]") is rejected: "branches have mismatched types:
  i64[2] vs i64[3]".

honk0 runs all four, printing the chosen branch's elements. `honki/run/stmt.honk`'s
`If` arm converts a branch only from the type its value was built at.

Fix: implement both joins in `honki/check/` and `honki/run/stmt.honk`; add
a case for each.
