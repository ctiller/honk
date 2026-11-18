# honki types an unannotated local by one value, not by unification

`docs/design/language/04.4-assignability.md` types unannotated locals
(`let x = ...;`, `var x = ...;`, `var x;`, `let x;`) by minimum-shape
unification across the initializer, assignments, mutations and uses,
adapting an unconstrained literal to the width its uses demand.
`honki/check/stmt.honk` types `var x = v;` by `v` alone, and
`honki/check/pending.honk` types `var x;` by the first value assigned to
it in its own block, so `honki check` rejects, with "expected a value of
type i32, got i64":

* `var x = 10; let y: i32 = x;`
* `var x; x = 10; let y: i32 = x;`

No case covers these.

Fix: unify each local's constraints before fixing its type, with an ok case
for each (literal width, and the ADT and array shapes §4.4 names).
