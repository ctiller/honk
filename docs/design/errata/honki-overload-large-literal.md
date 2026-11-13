# honki's ranking of a literal above `i64.max`

`honki/check/overload.honk` ranks every integer literal exact at i64, so
`f(9223372036854775808)` beside `f(u64)` is rejected and a generic beats
`f(u64)`; language §3.1 and §7.1 make `u64` that literal's default type
(tests/typing/float_literal_overload_rank.honk).
