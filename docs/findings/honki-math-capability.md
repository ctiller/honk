# `honki` and `tests/` lag `capability Math` and float-envelope tape choices

Language §12.2 (`docs/design/language/12.2-math.md`) and targets §5.5
(`docs/design/05.5-runs-threads-and-the-tape.md`) specify `capability Math` in
`math` (explicit in `program` rows as `/ { Math }`, with pure-Honk `<= 4` ulp
defaults and top-level wrappers `sin(x)`, etc., while `floor`, `ceil`, `trunc`,
`round`, `copysign`, `popcount`, `clz`, and `ctz` are pure `/ {}` functions)
and `honki` tape choices for multi-outcome float envelopes.

Currently `honki/` still models `math`'s transcendental and `sqrt`/`mul_add`
functions as `extern fn`s without `capability Math` or tape-driven float
envelopes, and `tests/stdlib/stdlib_math.honk`,
`tests/stdlib/math_accuracy.honk`, `tests/stdlib/math_extern_values.honk`,
`tests/stdlib/stdlib_vec.honk`, and `tests/typing/float_literal_lets.honk` call
`math` / `vec` functions without `Math` in `program main`'s row.
