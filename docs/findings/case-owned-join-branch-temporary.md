# Whether an owned destination copies a slice join's temporary branch

`let x2: i64[>..] = if c { arrf() } else { s };` (`arrf() -> i64[2]`,
`s: const i64[:]`) was dropped from `tests/codegen/if_array_slice_joins.honk`
because its oracle is doubtful. §6.4 rule 7
(`docs/design/language/06.4-control-expressions.md`) joins the branches as
a slice because `s` is one, and §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) ends `arrf()`'s
temporary with its branch block (`take(if c { f"a{n}" } else { f"b" })` is
an error), so the view the copy into `x2` reads has ended. Yet `honki` and
honk0 accept `x2` and reject `take(if c { arrf() } else { s })`.

Fix (undecided): say that at an owned-array destination each branch is
copied into it (no slice join), making `x2` valid (then restore the line,
`show(x2)` printing 56 then 789); or make `x2` an error and add it as a
reject case.
