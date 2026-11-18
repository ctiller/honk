# Which diagnostic a writable f32 reference to an adaptable float let gets

`tests/errors_tc/float_let_f32_reference.honk` passes `let k = 0.5;` to the
only `fn bump(x: f32&)` and expects `no matching overload for call to
bump` at 19:5. `docs/design/language/06.3-conversions.md` says such a `let`
"stores an `f64` ... but adapts to `f32` at uses" and "A writable reference
to such a `let` is a compile error"; no text says an adapting `let` cannot
bind an `f32&`, nor gives the `no matching overload` wording for a call of
a single, non-overloaded function (`docs/design/language/07.7-generics-and-monomorphization.md`
uses it only for a generic argument no `T` fits).

`honki` reports, at 19:10: "k is bound to a writable reference here,
through which it may change, while the use as a literal at
float_let_f32_reference.honk:18 relies on it keeping its initializer's
value, as a named constant (§4.4, §11.1); ..." (`honki/check/nonneg.honk`,
`judge_float_refs`). For `let k: f64 = 0.5;` it reports
"expected a value of type f32, got f64" at 4:10 of an equivalent probe, so
a plain single-function argument mismatch never says `no matching
overload` there either.

Options: (a) the case expects the §6.3 writable-reference error at the
argument (message and column change); (b) §6.3 states that an adapting
`let` is `f64` storage an `f32&` cannot name, and the case expects the
argument type mismatch at 19:10 in a wording the spec gives.
