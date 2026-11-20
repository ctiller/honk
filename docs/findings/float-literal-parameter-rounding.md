# Whether a float literal parameter rounds at f32 from its text or its f64

`docs/design/language/07.7-generics-and-monomorphization.md` (§7.7): a
literal alone binding an unconstrained type variable is a literal
parameter, "a constant of unknown magnitude that adapts wherever it meets
a concrete type", and "A single specialization body is generated for all
calls passing literals to that parameter". §6.3
(`docs/design/language/06.3-conversions.md`) rounds a float literal at
`f32` "once, from its text ... never through `f64`", but an unannotated
`let` of one "stores an `f64` computed once, but adapts to `f32` at uses
(rounding to `f32`)". Neither says which a literal parameter is.

With `fn fill<A, T>(xs: A&, v: T, n: i64) { for i in n { xs.push(v); } }`
and `fs: f32[>..]`, `fill(fs, 1.0000000596046448, 1); fill(fs,
-1.0000000596046448, 1);` prints `[1.0000001, -1.0000001]` under this
branch's `honki run` and `[1.0, -1.0]` under `honkc run`. With `fn
twice<A, T>(xs: A&, v: T) { xs.push(v * 2.0); }`, `twice(fs,
1.0000000596046448)` prints `[2.0000002]` and `[2.0]`. Both print
`1.0000001` for `fs.push(1.0000000596046448)` and `1.0` for a pushed
`let v = 1.0000000596046448;`.

Options: a literal parameter rounds at each `f32` use from the literal's
text (as a literal, §6.3), or from its `f64` value (as an adaptable
`let`, one body serving every literal passed, §7.7). §6.3 or §7.7 should
say which, and an ok case under `tests/` should print these values.
Related: `docs/findings/honki-literal-borrow-verdicts-uncovered.md`
item 1.
