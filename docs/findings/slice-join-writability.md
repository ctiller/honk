# Whether a slice join of writable arrays is writable

§6.4 rule 7 (`docs/design/language/06.4-control-expressions.md`) joins
array branches "as a slice when ... usage requires a slice" and says "Array
branches become whole-array views (`const T[:]`, §3.10)". §3.10
(`docs/design/language/03.10-slices.md`) makes a whole-array slice `const`
only "If the array is read-only", and §9.5's read-only origins
(`docs/design/language/09.5-writability.md`) do not list joins.

`tests/typing/branch_slice_joins.honk` reads the join as writable where
every branch is: `var w: i64[:] = if c { nums } else { more }; w[0] = 100;`
(`nums: i64[3]`, `more: i64[>..]`, both `var`) must print `100`, and
`bump(if c { nums } else { more })` with `fn bump(xs: i64[:]) { xs[0] += 1; }`
must write `nums`. Under rule 7's `const T[:]` both are errors (§9.5 slots;
a read-only instantiation).

Observed: `honki check` rejects the case at 47:23, "cannot assign through
this path (const, or a read-only instantiation, §9.5)", from the `bump`
call; for `var w` it accepts and runs, but `nums` stays `[1, 2, 3]`, so
the branch was copied, not viewed, which neither reading allows.

Options (undecided): drop `const` from rule 7's parenthetical (a join is
read-only where any branch is, as the case says), keeping the case; or keep
it and turn the writes at lines 98-99, 124 and 129 of the case into reject cases. Either
way honki must view, not copy, an array branch at a slice destination.
