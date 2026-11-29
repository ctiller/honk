# Is a global constant's value a fact for proofs?

proofs §4.2's floor (`docs/design/04.2-proof-automation.md`) lists the facts automation starts from: contracts,
parameter refinements, each initialization or assignment of a *local* or
struct field, branch and loop conditions, asserts, invariants. A global
constant (`let V = 1000000;`, language §11.1,
`docs/design/language/11.1-modules-and-globals.md`, never modified) is not on
the list, and neither is a refinement written on one
(`let V: i64 where it > 0 = 1000000;`). honkc follows the floor: `V > 0`
is unprovable, and even `assert V > 0 by { runtime_check(); };` stops
holding after a call with an effect row (honkc forgets it there).

bench/ meets this: every port's size is a global (`let N = ...; // BENCH_N`),
so a helper with `requires k > 0` cannot be called with `V`, a recursive
`fn make(depth) requires depth >= 0` cannot be called with `MAXDEPTH`, and
no loop bound derived from `N` bounds a counter. The ports work around it
with conditional `ensures` (`k <= 0 || ...`), or go without the proof.

Questions:
1. Is a global constant's value (its initializer, once evaluated, §11.1)
   a fact in the floor, as a local's initialization is? Or at least a
   global's declared refinement?
2. If not, may a compiler use it anyway (proving more than the floor), given
   that a program relying on it would be rejected by a compiler that does
   only the floor?
