# An untyped `let` of an initializer that never completes

`tests/errors_tc/diverging_initializer.honk` rejects `let v = if x == 0
{ return 1; } else { return 2; };` with "initializer has no value", citing
`docs/design/language/07.9-return-from.md` and §6.2, neither of which says
so. `docs/design/language/07.3-returns-and-placement.md` only gives such a
construct any destination type when one is written
(`let x: i64 = block { return 3; };`); it is silent on an untyped binding.

`tests/effects/termination_required_reject.honk` needs the opposite. Its
`go()` only calls `Stop::stop`, declared `ensures false`, so under §7.3 it
does not resume; `let v = with Stop { ... } { go() };` then binds an
initializer with no completing path, yet the case expects a proof-phase
rejection, so it must typecheck. `honki` (which implements §7.3) rejects it
at typecheck as the first case requires.

Decide whether an untyped binding of a never-completing initializer is an
error (then give the second case an annotated `let v: i64` or a statement
`with`), or is accepted with some type (then the first case is wrong).
