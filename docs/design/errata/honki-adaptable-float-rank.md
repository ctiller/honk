# honki's ranking of an adaptable float

honki ranks an adaptable float (`let k = 0.5; a(k)`, `a(n * 0.5)`) at
f64, not as a literal (language §6.3): `a(f32)` beside `a(i64)` fails.
