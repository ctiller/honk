# honki's `if` does not join arrays with slices (language §6.4 rule 7)

`docs/design/language/06.4-control-expressions.md` §6.4 rule 7 joins array
and slice branches as a slice, array branches viewed, when one branch is a
slice or usage requires a slice. With `s: const i64[:]`, `w, v: i64[2]`,
`arrf() -> i64[2]`, each passes `honki`'s checker and is stuck at run time
when an array branch is taken (a slice branch runs):

* `let x: i64[>..] = if c { s } else { w };` (or `{ arrf() } else { s }`);
* `let y: const i64[:] = if c { w } else { v };`.

honk0 prints the chosen branch's elements for each.
`honki/run/stmt.honk`'s `If` arm converts a branch only from the type its
value was built at. Different-length array branches (rule 5) are
`docs/findings/honki-stored-array-branch-join.md`.

Fix: view an array branch as the joined slice in `honki/check/` and
`honki/run/stmt.honk`; add a case for each.
