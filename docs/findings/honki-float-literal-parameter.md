# honki makes no literal parameter of a float literal

`docs/design/language/07.7-generics-and-monomorphization.md` (§7.7):
"When a literal alone binds an unconstrained type variable, the parameter
becomes a literal parameter within the specialization". In
`tests/typing/const_params.honk` (line 19), `fill(fs, 1.5, 2)` passes a
float literal alone for `v: T`, and `xs.push(v)` pushes it into an
`f32[>..]`.

`honki check` reports "expected a value of type f32, got f64" at 19:60:
`honki/check/literalp.honk` makes literal parameters of integer literals
only, so the float literal commits T to `f64`.

Fix: let a float literal (possibly negated) be a literal parameter that
adapts to `f32` or `f64` at its uses, as an integer one adapts.
