# honki's ranking of an adaptable float

honki ranks an adaptable float (`let k = 0.5; a(k)`, `a(n * 0.5)`) at
f64 only, not as a float literal (language §7.1, §6.3): `a(f32)` beside
`a(i64)` fails, as in tests/typing/float_literal_overload_rank.honk.
