# Whether a size's cycle through a later constant is a cycle or an early read

`tests/errors_tc/constant_initializer_cycle.honk` has `let A = B;
let B = A;` and `i64[A]`, and expects "variable B may be used before it is
assigned: globals initialize in declaration order" at A's `B`, its comment
saying only sizes resolve in dependency order. But
`docs/design/language/11.1-modules-and-globals.md` excepts from the
early-read error "in dependency order, a compile-time use of a later named
constant (§3.1)", and `docs/design/language/03.3-the-array-family.md`
makes "a cycle among sizes" an error. A's use of B is a compile-time use
(A is a size) of a later `let`; whether B is a named constant at all
depends on its initializer evaluating, which needs A.

`honki` reports the case's own diagnostic at 11:9, so the case passes; the
question is only whether §11.1 and §3.3 settle that oracle.

Options: say a named constant must be evaluable without the dependency it
is reached through (then the cycle is the error and the oracle changes),
or say a `let` whose initializer names an earlier-unresolved constant is
no named constant, so the read is early (the case stands).
