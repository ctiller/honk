# `honki` does not convert named-handler `unwind` values to the installation region type

`docs/design/03-effects-and-lowering.md` §3.1 specifies that a named handler's
`unwind e` is checked against and specialized to the result type of each
installation region. `honki/check/effects.honk` (`check_handler_unwinds`)
accepts named-handler `unwind` values that widen or adapt to the region's type
(`f32 -> f64`, `i64 -> f32`, flexible float literal `0.5 -> f32`), but
`honki/run/effects.honk` (`run_with`, lines 92–100) copies raw stack cells
without converting them to `g.nty[e]`.

Observed on `honki run` when the unwind is taken:

- `unwind 0.5` in an `f32` region prints `0.0` (low 32 bits of `f64` `0.5`);
- `let x: f32 = 0.5; unwind x` in an `f64` region prints `5.222099017e-315`;
- `unwind 1` in an `f32` region prints `1e-45`.

Fix: carry the unwind value's type (or specialize per installation) and convert
to `g.nty[e]` in `honki/run/effects.honk` (`run_with`), rounding flexible float
literals from source text for `f32` regions, and add acceptance cases under
`tests/effects/`.
