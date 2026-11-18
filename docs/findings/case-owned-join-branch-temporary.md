# Whether an owned destination copies a slice join's temporary branch

With `fn arrf() -> i64[2]` and `s: const i64[:]`, is
`let x2: i64[>..] = if c { arrf() } else { s };` valid? §6.4 rule 7
(`docs/design/language/06.4-control-expressions.md`) joins the branches as
a slice because `s` is one, and §9.2
(`docs/design/language/09.2-roots-and-depth-check.md`) ends `arrf()`'s
temporary with its branch block (`take(if c { f"a{n}" } else { f"b" })` is
an error), so the view the copy into `x2` reads has ended. `honki` and
honk0 accept `x2` and reject `take(if c { arrf() } else { s })`;
`tests/codegen/if_array_slice_joins.honk` covers the other joins only.

Fix (undecided): say that at an owned-array destination each branch is
copied into it (no slice join), making `x2` valid (`show(x2)` printing 56
with `c` true, 789 with it false), and add it to that case; or make `x2`
an error and add a reject case.
